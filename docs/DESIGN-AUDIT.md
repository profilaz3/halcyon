# Halcyon from first launch to a finished desktop

[New desktop themes on COSMIC 1.12](screenshots/studio/README.md) · [Compare the earlier native screenshots](screenshots/atelier/README.md) · [Settings guide](DEVELOPMENT.md#settings) · [Design review](#final-design-review) · [Starter settings](#first-launch-from-the-extracted-package) · [Verification record](#verification-record)

## Where to start

The biggest friction came from guessing which choices would move things, change the whole desktop or take effect right away. The revised flow gives each of these tasks a clear entry point.

| Goal | Route | What to expect |
| --- | --- | --- |
| Set up a new desktop | Get started → choose a look → bars → widgets → review | Try different setups before committing. The last step also explains startup and usage sharing. |
| Change colors and wallpaper while keeping the layout | Home → try a look → hold to compare → Review changes | Uncheck the parts you want to keep. Violet Hour adds a plum and lilac palette and Prism glass. |
| Preview a look with a keyboard | Ctrl+F → type Violet Hour → Enter | Enter compares. Tab reaches Review changes. Escape closes the preview. |
| Design a reusable look | Appearance → Edit theme → Create a look… | Start with your desktop, change the glass, match the bars, then save a copy or review and apply. Separate widget finishes stay in charge. |
| Tune the finish | Appearance → Materials → Widget glass | Compare real samples, try Music, Weather or Messages, and refine the selected finish. Widget lenses and native bar materials have different capabilities. |
| Try the Activity island | Desktop → Activity island | Play with the sample before adding it. The panel host is a separate choice and may require signing in again. |
| Check a monitor or recover a change | Widgets → Identify, or Changes → Undo | See which screen you are editing. Undo applies to the desktop change as a whole. |

## What I tested

I built the native app from source and launched Settings (`halcyon --settings`) with empty preferences. Halcyon has no account or sign-up step. I chose Slow morning, changed the bars, checked the widget choices, reviewed privacy, applied the setup and went to Home. The first review covered 36 destinations. In a later pass I resized one running window across 39 destinations, from 820 × 600 to 1280 × 800, using two virtual displays in an isolated Wayland session. The captures use a test desktop and sample data. Scores are design judgments based on these checks. There was no external user study.

The starting point was commit `06375b3e8`. The [earlier interaction review](DESKTOP-EXPERIENCE.md) tested individual controls. This pass looks at how well the whole journey works together.

## Final design review

I scored the workflow I could operate with the mouse and keyboard, with up to three points each for clarity and visual hierarchy and two each for predictability and recovery. Half points reflect tradeoffs visible during the walkthrough. These scores cover the surfaces reviewed here. They do not predict how quickly a new user will learn the app.

| Workflow | Score out of 10 | Evidence and remaining constraint |
| --- | ---: | --- |
| First use and review | 9 | The choices fit in a compact window and follow the latest selection. Applying a setup gives a single Undo. The full privacy disclosure is still dense at 820 pixels. |
| Home, search and navigation | 9 | Four looks, hit targets for visible surfaces and the three most useful appearance controls are available from Home. Small illustrations use sample content, so the preview can differ from an actual window. |
| Widgets and monitors | 9 | Select a display, check its number, try a finish, and keep independent overrides. Ambiguous displays are deliberately unavailable until they can be identified. |
| Building and restoring looks | 9.5 | A saved look survived a Settings restart, was applied and was reversed. The final review can require scrolling when many parts are present. |
| Glass and bar materials | 9 | Lens samples share a reference picture. The large preview uses the selected desktop. Native bars have their own optical limits. |
| Dock, panel and Activity island | 9 | The sample works before deployment. A nested COSMIC session kept three panel groups and a populated dock during changes. Switching panel hosts may still require another sign-in. |
| Everyday controls | 9 | Window placement, edge selection and schedules have distinct previews. Account providers, sleep and hotplug still need individual hardware and service checks. |

## Findings and acceptance checks

| Area | What the walkthrough exposed | A good result |
| --- | --- | --- |
| Welcome | An attractive illustration sits beside a list of steps. The controls do little to convey the appearance of the product. | A clear identity and an obvious first choice, including a way out. The whole bird and both actions fit at laptop size. |
| Pick a look | The compact gallery wraps to two cards in a space for three. There is no sense of the current selection as it scrolls away. | Fill the width, show what is chosen, distinguish the current desktop and keep choices provisional. |
| Bars and review | The shape caption can describe Islands while Full width is active. Privacy and startup fall below the fold on smaller screens. The desktop preview and final result can disagree. | Show the active shape, its availability and the actual draft. Make both switches visible, retain full consent text and explain when it saves. |
| Home and navigation | The desktop preview, starter cards and Settings surround have different visual hierarchies. Many pages leave a large blank strip between Back and the title. | Make the current composition the focus, retain drag/compare/Undo, clarify navigation and use consistent spacing at both sizes. |
| Widgets and displays | A warning, a display map and the default output can push the widgets themselves out of the first screen. Start is repeated on several rows. | Show a useful first screen and give the stopped service a clear way back. Keep display assignment, recovery and keyboard access. |
| Appearance and Desktop | A user is asked to match disconnected controls called Looks, Themes, Materials and Widget glass. A row of five nearly identical miniatures gives little guidance. | Show the scope of a change. Demonstrate it on a real composition with the selected wallpaper, colors and bars. |
| Shell and windows | Dock and panel samples vary between a single icon and a generic puzzle piece. Window previews are empty rectangles. | Recognizable, consistent applets and surfaces. Respect the configured layout and preserve actual applet lists. |
| Glass and themes | The current choices range from a dark wash to a bright rim. Setting widget glass alone does not explain what happens to the dock or Islands. | A distinctive optical finish with restrained edges. A coordinated theme across widgets and supported bars, with an honest fallback and reversible choices. |
| Everyday settings | The same gray styling hides hierarchy in short and long settings pages. Sparse pages repeat calls to action. | Readable groups and purpose-specific empty states in light, dark and high contrast. Preserve search, focus, motion preferences and saved layouts. |

## Implementation notes

These notes follow the implementation passes, including the defects each one exposed. The [verification record](#verification-record) covers the integrated build.

| Follow a task | Review the changes |
| --- | --- |
| Get started | [Welcome](#first-launch) · [Finding a theme](#finding-a-theme-during-setup) · [Choosing bars](#switching-looks-after-editing-the-dock) · [Changing your mind](#remembering-the-widget-choices-after-undo) · [Returning later](#resuming-a-saved-setup) |
| Use more than one screen | [Monitor identity](#choosing-a-display) · [Wallpaper per screen](#display-accuracy) · [Dock clearance](#space-for-pending-bars) · [Switch screens after Resume](#switching-screens-after-resume) |
| Build a theme | [Look studio](#look-studio) · [Bar matching](#coordinate-a-desktop-in-look-studio) · [Save a copy](#saving-a-personal-look) · [Apply selected parts](#see-the-selected-part-before-applying-it) |
| Understand the glass | [Prism](#widget-optics) · [Compare finishes](#comparing-glass-before-customizing-it) · [Refraction measurements](#fitting-the-actual-panel-and-dock) · [Battery behavior](#a-sample-should-explain-a-paused-effect) |
| Try everyday features | [Activity island](#using-the-real-activity-island) · [Edge menu](#edge-menu) · [Time of day](#time-of-day-without-a-location) · [Search](#finding-a-control-by-its-wording) |

### First launch

The welcome card uses the existing illustration at a 2:1 aspect ratio, with high-contrast type beside the bird and both actions visible. Step progress is legible without relying on color. Gallery cards use explicit tracks and tell people what the look contains. A fixed selection label follows the choice. The review now shows the sharing switch, its full disclosure and the startup choice beside the proposed desktop. It offers a preview of the edge menu handle. The default choices and the transaction boundary are unchanged.

The second pass caught a bird cropped too close to the right edge and the last line of the disclosure hiding under the footer. A regression test checks 820 × 552, 1024 × 674 and 1280 × 752 content areas. At 820 pixels wide, three looks fit per row. The first focused run after these fixes passed 42 setup and Settings tests.

Live resizing exposed a crash that fresh windows at fixed sizes missed. Changing the gallery from three to four columns moved the buttons into different rows, losing their state. A single grid now keeps the same children. A new five-size test reused the same window, reproduced the crash on the old layout and passed on the new one, including keeping the selection and switching back to the current desktop.

Trying After hours and then Slow morning kept the first look’s music player. Automatically staging a layout had been treated as a manual reorder. The wizard now follows the latest look until the person actually edits their widgets. Returning to the current desktop clears the automatic placement. Style-only looks do not reveal or rearrange widgets. A tighter gap on short screens also keeps the last dock option above Next. The combined setup run passed 69 checks with three opt-in tests skipped.

### Home and local previews

Home sizes its interactive desktop to the selected display. Wallpaper strips lead to a provisional preview with comparison, review and cancel. The applied style, widget finish and accent are visible when editing the current desktop. Each opens its own controls. A second pass removed a duplicate style button and replaced vague defaults with the applied style name, transparency and color value. Setup and release prompts wait while someone compares looks.

The desktop previews now agree on the installed applet catalog. Both regular and magnifying docks show the person's pins. With no pins, a launcher glyph and a note explain where apps appear. Unrecognized third-party applets keep the generic fallback. The public cover generator and sharing views remain separate. Five focused tests passed for applets, Home, comparison, page boundaries and bar navigation, followed by three checks of the refined Home.

### Navigation, displays and everyday editing

The sidebar uses the local Halcyon icon and retains its text labels, keyboard navigation and arrowless submenus. Settings groups and navigation take their tint from COSMIC. In high contrast the fill stays solid and the outline carries the selection. A Back row or tabs provide the opaque area needed above text fields. This recovers 30 logical pixels where the old spacer duplicated it.

At 820 pixels wide, Widgets now keeps the first switches next to the picture and places the display selector below the picture. There is one service start action in the overview. Individual editors and recovery actions remain available. Two outputs at the same coordinates used to cover one another. The map now falls back to separate buttons when rectangles overlap or a screen would become too small to select. Physical layouts, including negative coordinates, are kept when usable.

Desktop uses local wallpaper and icon illustrations for each destination. Appearance links directly to saving and browsing looks. Windows uses the selected color variant and title controls on recognizable sample windows. The empty shortcuts tab has a single Add button. A second pass fixed text wrapping beside widget switches, gave the tiny display map a fallback, and corrected the light-mode ink on dark illustrations.

The targeted navigation and monitor pass covered 13 tests, including 150% text scale, duplicate monitor positions, setup, search and widget recovery. Two further five-test runs checked window controls, narrow layouts, real route changes and gallery clipping.

### Widget optics

Prism bends a thin band near the rounded edge and splits the colors of the scenery slightly there. The center stays aligned with the wallpaper. It uses the existing wallpaper pass and uniform allocation. A settled pane requests no animation and tracks no pointer. The light and dark backings follow the ink. Prism is optional and the old default, personal tints, corner choices and saved links are preserved. In **Appearance → Materials → Widget glass**, the comparison strip has a one-line description of the selected effect.

I reviewed Music, Focus and Messages on desert, ocean and evening backgrounds. The first pass washed out small text over sand. The revision darkens bright scenery under light text and lightens the backing for dark text. Eleven focused checks passed, followed by a stronger shader check at 100%, 150% and 200%. It compares straight and bent image samples, validates both backings and checks that the untouched wallpaper, flat face and idle frames remain stable.

### Bar previews

The desktop miniatures and close-ups share the material calculation. An installed Islands host gets its native tint, highlight gradient, style floor and underlying bar opacity. A stock COSMIC bar keeps its own background. These are the normal, unmaximized bar colors. Refraction belongs to the widget layer and requires wallpaper pixels.

An early check compared an opaque bar to one without any material. The host keeps the tint and highlights even on opaque styles. The revised check varies opacity with tint held constant, then tests the tint separately. It verifies the opaque floor on Midnight, Terminal and Bauhaus, and transmission on Glass. A second pass fixed previews in setup that were drawing the current widget colors instead of the chosen look. The final eleven focused checks passed, including the wizard's live placement, cancel and apply paths.

### Materials

Five copies of the same weather reading hid most differences on a dark desktop. A single widget and, when available, close-ups of the real bars now preview the draft on the current wallpaper. The five choices below use a common band of light so you can judge transmission against the same dark and bright areas. Percentages describe the surface shown. The bar sliders stop at the host and style limits. The widget editor explains when a lens overrides the base opacity. Dock, Panel and Windows link to their own native controls. A missing host retains its stored choices and offers setup.

The first revision passed its interaction checks but dark specimens were still hard to tell apart. The second added the light band, made the panel and dock independent navigation targets and hid inapplicable controls. A combined pass with active-glass overrides, native scope changes, reset, Undo, clipping, light and dark themes and the new starter look passed 19 checks.

### Violet Hour

The fourth starter pairs the existing evening lake with Prism, a plum dock and panel, and light and dark COSMIC accent colors. The bars change only their native color and opacity. Island groups keep their positions and applets. An Activity Island that follows the panel inherits its colors. The explicit dark variant stays dark. Choosing a look does not turn the Islands host on.

The [cover](../assets/previews/violet-hour-cover.jpg) is a capture of the native renderer using public sample icons, a music fixture and a sample layout. The first pass lost the artwork at compact size. The second rendered the full player and brought the shader mask to the same scale as its card. The interactive Home preview uses the actual layout. Tests cover comparison, widget-only domains, a missing panel, personal finishes, active weather, custom refraction and a full apply and undo with the underlying COSMIC settings compared.

### Look studio

The original first screen showed a large preview and hid the controls for building a look. The new one keeps Wallpaper, Glass & weather, Dock and Panel next to the preview, with the name and optional description below it. Glass samples use the widget renderer. The picker makes it clear that changing glass replaces the shared weather effect and personal finishes still have priority.

A blank look previously started from Clean desktop, a preset that hides widgets. It now starts empty. I also found two different choices highlighted for the same result and an inactive Undo beside the draft controls. Equivalent choices now share a selection. Undo, Redo and their keyboard shortcuts work on the draft while the editor is open. The combined studio run passed 15 checks, including keeping the desktop file untouched.

### Display accuracy

After finishing setup in the running app, Home still showed the previous wallpaper until I opened Wallpaper. The COSMIC file already held the right choice. The shared picture now refreshes on apply and Undo, and reads the effective background for the output being previewed. A new check switches between an external monitor with a private background and a laptop using the shared one. It verifies that returning to the external display reuses its image and makes no writes. Late results do not replace the current one.

The setup preview now finds the bundled wallpaper for all four starter looks and respects a missing picture. Opening a theme or look directly also loads the local bar catalog. Six focused checks passed. I then ran a five-step resize sequence across all 36 destinations in one Wayland session without another crash.

### Make incidental changes explicit

Review now offers a switch for the new right-edge handle. It appears only for an untouched menu on first setup. Switching it off keeps the original menu settings. The preview uses the same handle rendering, side, opacity, length and monitor scope as the desktop. Finishing now mentions the bars when a preset changes their shape or behavior, even if no individual control was edited. The setup and Home run passed 72 checks with three opt-in checks skipped.

### Finding the right look

Themes now opens Look studio directly from the current desktop. A waiting look changes that action to Resume look. In Looks, the first row identifies presets that keep the layout, followed by a separate section for desktop setups that can move things. Both kinds open a review.

I opened every starter and curated setup, compared it with the current desktop, then returned to the gallery. Leaving a named studio draft and opening it again kept the name but originally lost the ability to undo that edit. Name and description edits now group consecutive keystrokes as separate field changes. The revised 15-check run included Undo, Redo and resume in a differently sized window.

### Coordinate a desktop in Look studio

Match bars to widgets uses the preview’s light or dark tone and opacity as a starting point for the dock and panel. It leaves positions, applets and sizes alone. The action names just one bar if there is only one. When an installed Islands host can group a horizontal panel, a separate switch previews that layout. It never switches the session host. Local display arrangements stay local.

I tested the action through a real review and Apply, reopened the editor and undid it. The only four native keys that changed were the two backgrounds and opacities. The pass also caught a stale focus outline after leaving the panel picker. The tests exercise a missing bar, a vertical panel, parked edits, grouped overrides and narrow layouts.

### Keep Undo for the desktop

Finishing setup created “Changed Settings app” solely for the first-run flag. The Preferences journal confirmed that the only affected field was `/onboarded`. A new test failed on the previous behavior. The flag now uses the same locked, crash-safe store with the existing Undo record preserved. The test applies a setup, finishes, undoes the look, and checks the old desktop returns without reopening setup. The setup and transaction run passed 106 checks with three opt-in checks skipped.

Review now mentions a missing weather city only once. The final compact screen keeps the recovery hint above the buttons.

### Materials at compact width

All five material choices fit together at 820 × 600. The first pass wrapped the check mark and made the selected card taller. I now check the height after choosing each finish. A softer band of light runs behind the same real tints. The single-bar preview keeps space for its label and gives vertical bars more room.

Some styles raise widget opacity for text contrast. On Slow morning, a request for 38% transparency could show only 8%. The slider now explains that difference. It also distinguishes the bar’s native opacity from the material, and a style with no card background from one using its full tint. The saved opacity stays as requested.

### Try the Activity island first

Add Activity island now sits beside the page title when available. If the top panel needs attention, its recovery action still comes first. The real interactive capsule sits on the desktop wallpaper. Its music sample uses the bundled cover and the same thumbnail and tint path as the applet. Trying the samples leaves music, meetings, messages and settings untouched. Presets explicitly say when they save. There is a separate, labeled action for turning on a disabled source.

The native tests exercised playback, collapse, notifications, replay, calendar, a transfer, source rules, presets and Undo. The compact preview, tabs and controls fit above the presets. I also checked the disabled state and a light theme.

### Edge menu

All three styles fit across the compact page and their diagrams follow the chosen edge. The full menu and handle now sit on wallpaper. When widgets are stopped the primary action starts them. Open now works with a manually started process as well as the background service. Preview mode explains why it cannot open the desktop menu.

The 23 checks covered the three service states, emitted commands, menu behavior and Undo. I reviewed the left-hand grid at four columns and the right-hand list. No test started a live service.

### Time of day without a location

The first screen now opens solar, fixed-time and display rules directly. Only sun-based schedules need a city. Opening and cancelling each editor creates no rule. Existing schedules keep their status and priority controls.

Testing a location in a different time zone also exposed a misleading combination of a local clock and a distant city name. The configured view and the next-switch line identify the computer’s time zone. Darker skies sit behind the time labels, with brighter color near the controls. I verified light and dark, both widths, all three draft types, and the widget-only path. Six focused checks passed.

### App settings and update notes

The five rows now show useful state even with explanations off. Privacy reports whether usage reporting is on. It no longer implies that optional services such as Weather never contact a provider. The running version is visible without opening Updates. Starter themes in What’s new opens Home and Back returns to the notes.

I visited startup, interface, privacy, updates, release notes and Help. The seven-check run covered all settings in light, dark and high contrast, the compact landing, stopped services and every destination in the current release notes.

### Choosing a display

The numbers on the map, in Identify and in the widget default buttons now agree. Mirrored, unnamed or ambiguous outputs keep their place in the count. Halcyon only assigns a display it can distinguish. The selected screen shows its name and connector, and a second press of Identify leaves the badges in place.

I switched the preview on the second Wayland output and checked the badge on the first. The native display tests also cover three ambiguous outputs before one selectable screen. Previewing it leaves the saved configuration unchanged.

### A more recognizable Changes entry

The area list used to appear in both the heading and the timestamp line. It now appears once. For the exact look or style Undo targets, the heading uses the same name as the footer. Older entries keep their generic title when the local name is unavailable. This needs no new data in the journal. I checked the saved setup, named row, unrelated record and missing-name fallback in a 37-test pass.

### See what the base finish contributes

With Soft and a teal accent, the text contrast rule made Frosted, Clear and Liquid appear nearly interchangeable. The text-free plates now show each base finish. A caption gives both values when readability changes transparency, while the large widget keeps the applied result. The contrast check itself is unchanged. Tests compare the captions to the palette and check equal tile heights at both widths.

### A consistent background behind choices

The full test suite found seven shades in a row of pixels above the Digital clock tile. The diagonal group background varied behind choices in the same row. A vertical tint for lists keeps the same background behind each item. The original Clock gallery pixel check and Materials tests then passed unchanged.

### Direct Looks launch and material controls

Opening Looks directly should load only the icons its scenes need. The first implementation opened the whole bar editor. The catalog now reads once from the profile store, without building a draft, checking the panel or writing preferences.

The former layout check required five tiles at least 150 pixels wide in 696 pixels of content. The updated check measures the shared live preview (at least 300 × 150), five choices on the same row, each at least 130 × 120 at laptop width and 150 × 120 on the larger screen, and the right edge of each control. The setup, gallery, materials and glass checks passed together.

### Surviving a fresh renderer

Switching from the 820 pixel glass preview to a new 1280 pixel renderer with the same scene reproduced a stale texture view panic. The new renderer could compare equal to the old device. Cached resources now belong to the specific pipeline that allocated them. I rendered the same Prism scene on three fresh renderers, including a size change, compared the repeated frames, and replayed the original settings flow.

### Finding a control by its wording

Search now finds all four starter looks on Home, Create a look in Themes, More widgets, the three schedule starters, and Prism in Widget glass. Fixed times and connected screens have the same anchors before and after a rule is added. Searching for a link from Materials opens the slider at its destination. Live percentages and hex values stay out of the list. Both the label-to-result and result-to-screen tests passed. The query tests also verify the first result and anchor.

### Comparing glass before customizing it

The compact editor left a blank strip beside the preview and offered six names with no visual comparison. The new layout shows one live 16∶9 preview and six static, captioned samples captured from Halcyon’s native renderer. Only the large preview uses the live wallpaper. Choose Music, Weather or Messages to try the shared finish. Editing one widget keeps that widget in the preview, with Follow reflecting the linked, shared or off state.

A first revision crashed while opening per-widget adjustments. Keeping the Customize button in the same layout slot fixed its native state during expansion. Tests exercise the real controls at both sizes, compare configuration bytes after sample switches, change Prism, open adjustments and undo. The individual Weather test also switches finishes, edits tint, follows a link and saves a copy.

### Music at medium widths

The cover stayed at 44 pixels until the card reached 440 pixels wide. It now uses space left after reserving the playback column and, with multiple players, room for Auto. The shared glass example at laptop width grew from a 44 to a 92 pixel cover. I checked nine size and player combinations, the timeline and transport bounds, seeking and the light centered on the artwork in software and GPU renders.

### Individual widget previews

The finish editor previewed glass, then the widget's own settings could show a different card. All 13 card editors now use the selected shared or individual finish on a centered crop of the same wallpaper. The chart preview uses its actual column in Markets. The reserved layer keeps the live media and note controls in place while a picture loads. An initial compact test caught a 36-pixel music preview caused by shrinking a fill-width card. The revised layout passed at both window sizes, along with checks for changing and disabling glass, keeping changes out of saved preferences and fitting narrow pages.

### Clock placement and responsive glass

A card-backed Clock now previews glass at its actual position on the selected display. Bare clocks keep the wallpaper depth treatment. Each preview retains its own cropped wallpaper texture while a clock moves or changes tint. Changing the crop, image or renderer rebuilds the resources that need to change. The preview has no animation timer. Native checks confirmed that the lens moves with the card and leaves other pixels unchanged. A second pass of all ten focused checks covered dragging, resizing, depth, independent previews and the widget editors. I repeated the run after a concurrent build replaced the test binary that also runs the image workers.

### Switching between color families

Trying Violet Hour on a Slow morning desktop exposed a teal title bar in the middle of the plum preview. Violet Hour now specifies the background, primary and secondary colors of both light and dark COSMIC windows. It preserves the selected mode, fonts and icon theme. In Review, clear Appearance to keep existing window colors. A preview regression check covers all three surfaces and the accent. Another verifies that clearing Appearance leaves every window color key untouched. Both passed alongside apply, Undo and Look studio.

### Home and the real desktop side by side

A live desktop showed album art and transport controls where Home still said “Artist · Album”. Music, Notes, Focus, Projects, Folder, Devices, Messages, Markets and Data tiles now render example cards at the actual widget dimensions before scaling. No player, phone, watchlist or folder is opened for that miniature. The compact agenda and system readings retain abbreviated text at small sizes. A regression check compares pixels after changing a private path, preferred player and watchlist, then requires the player sample to change when artwork is hidden. Repeated copies, recipes, comparison, navigation and the settings editor passed eight focused checks.

### Clearer finish choices and warm window colors

The current finish used to lose its name when it matched a stock preset. Look studio now shows the name once, with “From my desktop” underneath. “Skip this part” leaves a saved look independent of the effect. Classic restores the original lens and leaves any stored personal finishes alone. The same six native reference images appear here and in Widget glass. The first pass let the wider specimens spill into the next tile. A pixel check now verifies a clear gutter at three window sizes. Eight focused checks passed, including undoing Classic, retaining personal finishes and recognizing an active Prism preset.

Racing Orange now supplies warm gray window surfaces for both COSMIC variants. I previewed it over an existing teal theme, applied it in a separate COSMIC session and reverted it from Looks. The app preferences matched the original, including both widget positions.

### Getting back to an unsaved look

After a restart, changing a recovered Prism draft to Crystal left Review disabled. “Matches your desktop” was being used for every reason Apply might be unavailable. I reproduced it in COSMIC and in a native regression test. Review now refreshes a restored draft without writing anything. Only the final confirmation can apply it. A conflict opens the existing choice of current or previewed value. A blocked part can be inspected and left out. The footer checks for blocked parts without formatting the whole list of explanations on every frame.

The regression test failed before this change. It passed after reopening the serialized draft, choosing Crystal, checking the unchanged file at review, applying and undoing. Seven focused tests passed. I also reopened the same real session draft from Themes and checked that Review was available and the app preferences were untouched.

### Reviewing exactly what will change

Applying the recovered Crystal look changed only its effect preferences in the test home. Undo restored the exact prior app settings. Reviewing a one-part look originally offered three shortcuts that did the same thing. Now shortcuts appear only if they offer different, nonempty choices. “Style only” covers the widget finish as well as COSMIC appearance. The summary names the lens, for example “Crystal glass”, instead of calling it a wallpaper effect. A lock and “Skip this part” distinguish leaving out a part from copying it from the current desktop.

Twelve focused checks passed across review, saving, comparison, conflicts, full layouts and Constellations. The one-part test checks the visible name and absence of redundant shortcuts. An additional test iterates all 511 nonempty combinations of the nine parts with and without Constellations installed.

### Saving a personal look

I made [Sea Glass](screenshots/atelier/look-studio.png) from the current desktop, selected Frosted glass and matched the bars to the widgets. Save added it to the local library without modifying the desktop. The first saved row just said “Saved look”. Now the same list shows the bundled wallpaper and accent or a palette sample, the name and a short description. Long descriptions end with an ellipsis. Browsing never reads the file named by a personal wallpaper path. Saved widget styles share the same treatment.

I restarted Settings and reopened the new row at 1280 × 800, resized it to 820 × 600 and back, then applied the saved look. The app’s effect preference changed. Of 24 inspected bar, app list and Islands configuration files, only four changed, the color and opacity of each bar. Undo restored the prior preferences and all 24 files. The native tests include a long description, an offline photo, light and dark windows, two widths, activation and cancel. Ten focused checks passed.

### A shared card needs a shared finish

When Clock, Weather and Calendar live inside Daily overview, the pane belongs to the group. I found that the editors could show and change the dormant standalone finish. All three now identify Daily overview at the finish control and open its glass editor. Separating the widgets restores their own choices. The clock sample uses the same host when placing its pane.

The compact calendar sample also exposed a readability setting that had no backing effect on a separately transparent Daily overview. **Easier to read** now temporarily adds one, with a link from Daily overview. Turning it off restores the transparent preference. Eight focused checks passed, including the three grouped and standalone editors, individual widget samples and the clock stage.

### A search should open the look you named

In a live compact window, Ctrl+F and “Violet Hour” returned to Home. The result left the old picture on screen and pressing Enter again did nothing. A regression test reproduced it with Racing Orange. All four names now open the same temporary preview as clicking a starter. The comparison button takes focus. Back returns to results, and dismissing the search restores the previous picture even if the search started in another preview. The check includes the original settings file, review and cancel controls, and an earlier Racing Orange selection. Seventeen focused navigation and keyboard checks passed.

### Labels that match the visible card

The full title and search checks caught a conflict between the shared card’s name and the name of the control. Clock, Weather and Calendar now keep the **Glass finish** label. The value names the card you will change, for example **Daily overview · Prism**. A standalone selection still says **This widget only**.

The **Text on busy wallpapers** link in Daily overview opens the existing **Easier to read** switch in Materials. Searching for either wording goes directly to that switch. I checked the [Calendar sample with and without backing](screenshots/atelier/README.md#when-text-gets-lost-in-the-wallpaper). Turning the switch off restored the transparent card. Eleven checks passed, including both directions between the visible labels and search results, the link destination and the two forms of inheritance.

### Preview the panel the person chose

At 150% display scaling in a light Settings window, the Violet Hour panel was plum but the sample Activity island was pale gray. The sample had no panel process to supply its color. It now takes the panel draft’s background and opacity, using the applet’s own text contrast and minimum opacity. Recoloring keeps the sample playing. **Dark** stays independent.

I applied Violet Hour, restarted Settings, checked the corrected sample and used Changes to undo it. I followed the same path with Racing Orange. Both reversals restored the test profile’s original preferences. Two native checks covered the interactive samples and the colors and opacity of the rendered pixels, including the independent dark choice.

### Skipping setup on a short display

At 820 × 600 with 150% display scaling, **Set up later** landed on a Home picture with a Files window behind the transparent clock. The right column overlapped, and the sample bars obscured Weather and part of Projects. The illustration now omits the window when there is no clear space. Windows remains available under Desktop. Until real measurements arrive, the preview and widget service share the same column sizes. Returning to a taller screen restores the full heights.

The panel illustration now gives priority to the widgets when space is tight. I repeated the checks with a dock, a top panel and a vertical panel. The widget positions and drag scale stay the same. The current desktop in Widgets uses the same live bar palette as Home. A preview of a proposed look still uses its own colors.

The first screen now fits the reminder. **Hide reminder** removes it, and **Open guided setup** stays on Widgets even after the widgets start. I followed this route back to Welcome in the live window. The tests cover both running and stopped widgets. [See the second pass at 150% scale](screenshots/atelier/README.md#a-second-pass-at-150-scale).

### Opening Widgets from the compact sidebar

Launching Widgets directly leaves the compact rail closed. Clicking Widgets opens a submenu and takes another 112 pixels. That was enough to push the card list below the display map. At 820 × 600 the layout now fits both side by side with the menu open. The same row shows Auto and both numbered displays.

I reviewed this with an update notice and an Undo bar present. The first pass still wrapped the second display onto another line. The regression now checks that both choices line up, that the first switches and Open guided setup stay above Undo, and that the map stays separate from the controls at both widths. Fifteen targeted checks passed.

### Search with an open submenu

At 820 × 600, opening Widgets from the sidebar and pressing Ctrl+F could close Settings. Opening a submenu had already made room for a text field. Search tried to create another copy with the same identifier in the results. A native test reproduced the crash before the fix.

The sidebar, results pane and keyboard shortcut now agree on which field is visible. I checked focus, query entry, both width transitions, collapsing the menu and opening the guided setup result. All 35 targeted keyboard and search checks passed.

I repeated the search on the running app from Widgets, Appearance, Desktop and App settings. The first fix left the setup link visible but hard to pick out. Search now focuses Open setup, Resume setup or Open guided setup as appropriate. A second Enter activates it. Tests cover all three states and Back to the results.

### Four looks, one layout

Racing Orange and Violet Hour already suggested a coordinated desktop. Tidal Jade and Dune Paper could leave the previous look’s dock, panel and windows in place. All four now offer the same five parts at Review. Clear the parts you want to keep. Applying a starter preserves mode, applets, widget positions and separate pane choices. Old saved copies keep their stored values. The new starter covers are captures of the native preview components.

Testing all twelve switches exposed a second problem. Dune Paper kept the previous glass opacity and corner size. It now uses the Paper family’s own opacity, radius and border. The round-trip test covers every direction, including switching to and from the frosted Tidal Jade finish, with Undo after each switch.

### Applet contrast in daylight and at night

A pale panel could make the clock and status icons disappear when COSMIC was in dark mode. The reverse happened on a plum panel in light mode. A fixed RGB background leaves the applets following the current system mode. The [Dune Paper comparison](screenshots/atelier/README.md#dune-paper) shows what that meant in a running desktop.

The starters now pair the native light or dark bar setting with the appropriate window palette. Match bars to widgets follows the widgets’ light or dark tone and adjusts opacity. The exact colors come from those native palettes. The Settings samples use the desktop’s two stored surfaces, refreshed with the bar settings. Explicit custom colors are still supported.

I applied all four looks on a nested COSMIC desktop and switched modes with the panel running. The applet clock and icons remained visible. Undo restored the previous Halcyon preferences and all 24 tracked files for the dock, panel, pins and Islands after each look. A native test also checks the two surfaces in the Activity island preview before and after a color change.

### Rendering the Activity island

The applet asked libcosmic to look up the panel theme while composing the capsule. That lookup opens configuration files, even for an unchanged theme. The applet now uses the active theme installed by libcosmic at startup and updated by its normal theme subscription. An embedded sample gets the selected panel’s colors from the Settings snapshot. The **Dark** override still works independently.

I traced the existing `measure_island_renderers` test in its tiny-skia child process with three scenes and 20 renders per scene. Each run had an isolated dark system preference. Counting `openat` calls whose path contained `com.system76.CosmicTheme` gave 4,686 attempts with the default panel and 4,566 with either explicit variant. The revised version made six in each run, all mode lookups. Counts include attempted reads of missing files. This check measures configuration access. Frame rate was outside its scope.

In the final captured frame the background and alpha mask agreed with the earlier run. The test harness starts with libcosmic’s built-in theme, so some of the text and raised controls use a slightly different gray. The average absolute difference across all channels was under 0.30 on a 0–255 scale for each variant. Separate tests cover text and accent contrast.

### Using the real Activity island

I replaced the center clock in the test session with the packaged Activity applet entry pointing to this source build. A nested COSMIC compositor ran the Islands host, the wallpaper service, the regular clock, workspace and status applets where configured, and the notifications service. A local media player supplied the track and artwork over MPRIS. The test used a private session bus and two virtual outputs.

The [real island and the Settings sample](screenshots/atelier/README.md#the-activity-island-in-use) followed Violet Hour and Dune Paper with Settings in the opposite color mode. I paused and resumed the test player from the real island and checked the desktop Music widget. Pausing the Settings sample left the player running. I went from Music to Activities, opened New timer, used the list to return to Music and collapsed the island.

I then created **Sea Glass** with Frosted glass and matched bars. Saving it left the desktop alone. After a Settings restart I found it in **Your looks**, opened Review and applied all nine parts. Only the glass preferences and four bar values differed from the original setup. I opened the island over that desktop and used Undo. The widget preferences and all 24 tracked desktop files matched their starting values.

### Measurements and parts that should stay put

The integrated tests caught two inaccurate previews. Older desktop versions can report a current widget height without a separate natural size. Applying the new first-run estimates to that data overrode the height of the System monitor. Only the in-memory placeholder now uses the first-run estimate. The test follows a draft through a trip to another Settings page and a layout update in the middle of a drag.

Choosing only Panel also shifted the icon in an unchanged Dock and showed it with different colors. The preview now fits each edge independently and keeps the running palettes when Appearance is excluded. The native regression compares the entire band of pixels occupied by the untouched bar. Both the panel-only and dock-only cases passed.

### A look with just three parts

I opened **Appearance → Browse & save looks → Create a look… → A blank look**. Selecting Prism and then **Match bars to widgets** produced a draft with Widget style, Dock and Panel. The first draft described both native palettes as “Custom tint”. Review and the editor now show the actual choice and opacity. Tests cover system, light, dark, explicit tint and opacity by itself.

### See the selected part before applying it

On a compact display, choosing **Style only** initially left the two excluded bars in view while the selected Prism finish fell below the fold. A second heading repeated the purpose of the review. The editor now uses the same adaptive columns as other comparisons. The name and **Back to editing** sit below the preview and the checklist is alongside it. The page keeps one scroll area when it has to stack.

I checked a recovered one-part look, a three-part draft and a five-part copy of Violet Hour at laptop size. The test picks **Style only** and checks that all three rows stay above Apply at 820 × 600, 1280 × 800 and back at 820 × 600. Returning to the editor leaves the settings and desktop files unchanged.

### Reproducing the illustrations inside Settings

The four starter covers and six glass samples are fixed captures of Halcyon with sample data. The large preview responds to the user's desktop. Small cards do not run a shader apiece. To reproduce the images in a scratch directory on a Vulkan system, run these commands from the repository root.

```bash
out="$(mktemp -d)"
HALCYON_COVER_DIR="$out" HALCYON_GLASS_STILLS="$out" WGPU_BACKEND=vulkan \
  cargo test --release --locked -- --ignored --test-threads=1 \
  capture_starter_covers capture_glass_stills
printf '%s\n' "$out"
```

All four packaged covers reproduced byte for byte on the Radeon renderer. The six reference swatches matched byte for byte with Mesa software Vulkan. Both capture tests also ran on NVIDIA. Pixels vary across renderers. The automated checks focus on visible edges, geometry and contrast.

### Fitting the actual panel and dock

A controlled comparison exposed a problem that checking tint alone could miss. In the isolated session the desktop initially had no power or login service, so it correctly suspended the effect. I supplied the test compositor with a private bus reporting a ready, unlocked session on external power. I then changed only refraction from 0 to 100. The first active lens extended four pixels below the player.

COSMIC reserved 124 pixels on this output. The top panel used 44 pixels and the bottom dock used 80. The old estimate counted the icons and margin, missing the padding on each side of the bar. Setup and the runtime now share the same calculation, including the distinction between a stored margin and an active screen gap. A change in usable area also refreshes the affected display immediately. I repeated the measurement after changing the panel and dock padding together. COSMIC resized the desktop and settled on the same total reservation, now split 52 and 72 pixels.

| 1440 × 900 desktop | Music bounds, inclusive | Pixels changed | Outside the card | Inside the central area |
| --- | --- | ---: | ---: | ---: |
| Floating top panel | x 53–468, y 585–728 | 16,367 | 0 | 0 |
| Same panel flush against the top | x 53–468, y 584–727 | 16,347 | 0 | 0 |
| Eight pixels moved from the dock to the panel | x 53–468, y 593–736 | 16,383 | 0 | 0 |

The central area excludes a 26-pixel band along all four edges. Restoring refraction to 55 reproduced the original image pixel for pixel. Switching the whole effect off also changes the blur inside the card, as shown in [the live comparison](screenshots/atelier/README.md#prism-on-the-desktop). Other desktop components that reserve screen space can still make the position an estimate.

### A sample should explain a paused effect

Using the private bus, I sent sleep, lock and battery events one at a time. All three produced the same paused Music card. Each return to an active session restored the exact pixels of the original card. This tests the app’s response to service signals without locking or suspending the workstation.

The glass editor kept showing the full lens, leaving the reason for the difference in another section. It now [explains the pause beside the sample](screenshots/atelier/README.md#why-the-sample-can-look-different-on-battery). On a laptop the power switch is right there. It stays available through **Customize finish…** on external power. An individual widget or a saved finish cannot silently change the power policy.

A second pass exposed another mismatch. Saving just this preference said “Saved · Wallpaper”. An isolated power edit now has its own label in the same transaction and history mechanism as glass. An edit affecting other wallpaper settings keeps the broader name.

I tested the switch in the running app with the isolated battery service. Both the confirmation and Undo read **Pause on battery**. **Changes → Open** found the control again after power returned, and Undo restored the original preference. Ctrl+F and “pause on battery” took me straight to the same switch under weather effects without changing any settings.

### Real first-run Undo at 1080p

Correcting bar spacing exposed a bug in the development build. I applied **After hours**, changed the dock corners and added Weather alongside Clock and Music. Undo reported that another app had edited the setup, even on a fresh profile.

The clock’s top edge was 40 pixels down a 784-pixel workspace. Reading that position back from a JSON receipt could move the stored number by one representable floating-point value. Exact comparison then rejected a valid Undo. Enabling round-trip parsing preserves the number. A separate check still rejects real edits and keeps the receipt for recovery.

I reopened the failed profile in the corrected build and recovered the original desktop. A new walkthrough at the same size produced the same saved settings as the first one. Undo removed the generated preferences and left zero generated COSMIC files on the initially empty desktop. I reopened the result, resized to 820 × 600 and used **Change choices** to return to the earlier review without applying anything. [Compare the two builds](screenshots/atelier/README.md#going-back-after-setup).

### Space on a maximized window

The small-window test hid a problem at 1920 × 1080. On the dock step almost half the window separated the preview from Next. The setup sheet now stays centered with a common maximum height of 824 logical pixels. The preview is larger, the action row stays in place from the first choice through Review, and the surrounding color follows the chosen look. The color comes from the profile’s existing swatch. There is no background capture or animation, and high contrast uses the solid system surface.

I inspected the dark and light versions at 1920 × 1032 inside the title bar. A native test follows the action through all four steps, checks the privacy disclosure and repeats the review at laptop, portrait and desktop sizes. The earlier 820-pixel case still fits three choices per row. A large display now fits five.

### Switching looks after editing the dock

Three regressions reproduced against the earlier build. An auto-hiding dock was described as **Hide if covered**. Choosing only rounded dock corners and returning to **My current desktop** left other controls on the previous look. Undo restored the desktop but **Change choices** had lost the rounded corners.

Setup now offers the dock’s three native choices. It carries an explicitly selected value across a look change and recomputes the rest from the chosen desktop. **Keep mine** clears the edits. Tests cover older two-choice drafts and all three current modes. I ran Apply, reopened the saved setup, undid it, returned to Review and applied again. Both attempts set the exact auto-hide mode and 12-pixel corners, and Undo removed the added settings.

### Space for pending bars

A left-side dock was hidden, so the clock sat 24 pixels from the left. Choosing **Always visible** still placed the clock at 24 pixels, under the new dock. Setup now uses the same planned bars for widget placement and for the picture. The test produced 88 pixels of clearance with the dock attached and 94 with it floating, including the gap. That placement survived reopening the draft. **Keep mine** restored the original clearance, with no changes to the active dock. A separate two-screen test confirms that a bar assigned to one screen still clears only that screen.

### Finding a theme during setup

**Pick a look** used to put the four choices that preserve a layout below the full desktop setups. The first row still starts with **My current desktop**, Everyday and Slow morning. The next choices are After hours, Violet Hour, Racing Orange, Tidal Jade and Dune Paper. The four theme cards say **Keeps layout** and name the finish. They keep existing widgets and positions. A new desktop with no custom arrangement will still show the Halcyon defaults. At 820 × 600 I could see two of the four before scrolling. At 1280 × 800 I could see all four.

[Compare dock controls at 1080p and 820 pixels](screenshots/atelier/README.md#dock-and-panel-at-1080p). **Keep mine** retains the current bars. **Use look and edit** brings in the look’s shapes and visibility choices. A plain **Customize** is enough when there is no preset to bring in.

### Remembering the widget choices after Undo

I applied After hours with rounded dock corners and Clock, Music and Weather at 1920 × 1080. Undo restored the empty desktop. I reopened setup at 820 × 600 and chose **Change choices**. Review remembered the look and dock but showed five default widgets. The same failure affected the order of a combined card and placements on a second screen.

The completion page now shows the applied layout separately from the choices that produced it. Setup keeps one layout draft on disk with its existing size and field checks. A successful Undo returns the original draft for editing. Until the next Apply the real desktop remains untouched. A layout from an earlier version whose choices were already lost cannot be reconstructed from its name.

I also found that **Back** on the restored Review showed a completion page for a change that had already been undone. Back now skips obsolete completions and repeated pages, including when they came from an older draft. Leaving a one-off edit clears its shortcut to Review so the next ordinary **Next** includes the widgets step.

### Fitting a real 820 × 600 desktop

Shrinking the Settings window changes the space for controls. Shrinking the display also changes the space for the widgets. On a 1920 × 1080 display, After hours could stack Clock, Music and Weather vertically. On the 820 × 600 display, the 490-pixel clock left too little room for a second column and Apply stayed disabled.

The normal column layout still has first choice. When it cannot fit, setup tries rows in the chosen order, then the same options with the standard desktop gap. The example now puts Music and Weather side by side under Clock. The search has at most four passes over the visible cards. Manual layouts continue to reserve the positions of existing widgets. A preview with no pending placement skips the search and the old visibility lookup.

[Compare the small-screen results](screenshots/atelier/README.md#reopening-on-a-smaller-display). In the release build I started at 1080p, applied the three cards, undid setup and reopened the choices at 820 × 600. I used Back and Alt+Left to reach the widget picker, then returned to 1080p and applied again. The preferences matched exactly. After Undo I applied at the smaller resolution, verified that the two lower cards had different horizontal positions and undid again. All three undos restored an empty preferences directory.

A regression check decodes the written positions, compares them with the preview, checks all three original sizes and verifies that an even narrower display refuses the layout. A separate full-screen test checks both window sizes with a large existing clock. Its second run used to rely on losing the first draft. It now verifies recovery before starting the next size from a clean fixture.

### Saving every widget choice

I selected Data tiles from the bottom of the setup list. The completion page claimed to have enabled it, but the preview no longer showed it and its saved switch was absent. Data tiles now uses the same transaction as the other tools. The new check toggles each of the 13 individual widgets twice, reloading the saved layout after every change and checking all other switches too. Daily overview combines three of those widgets and has a separate test. In the release build I applied Clock, Music and Data tiles together, verified the stored switches and undid the whole setup.

### Resuming a saved setup

After closing the Undo screen I saw a number in the sidebar, a clipped **Resume setup** card and a separate **Resume** in the footer. **Unfinished changes** said nothing was waiting. The regression test leaves the same setup from Home, Widgets, App settings, Changes and Unfinished changes.

Home and Widgets now use the setup card. Changes and Unfinished changes share the saved drafts list. If a page has no way back to a particular draft, the footer still offers it. At each destination the test checks that the one available action fits above the bottom edge and opens the expected step. After Undo, **Resume setup** goes directly to the editable review. This saves a second trip through the completion screen.

### Switching screens after Resume

The screen menu listed two connected displays. Choosing the second one left the preview on Automatic, with the wrong aspect ratio. Setup had been waiting for a new monitor event even though Settings already knew about both screens. Both ways of reopening setup now initialize the preview from the current displays.

The regression tests first reproduced an empty display list and a return to the completion screen. They check both entry points, the selected display name, the dimensions of the preview and the saved preferences. Leaving first use acknowledges setup. Editing a resumed preview must not move widgets on either screen.

In the release build I [selected the second monitor](screenshots/atelier/README.md#finding-a-saved-setup), left setup, then resumed from Unfinished changes. **Your widgets** still showed that display. Moving Clock, Music and Data tiles and clicking Next kept the desktop unchanged. Apply wrote three assignments to the second screen. Undo restored the prior preferences.

## Verification record

The walkthrough used isolated desktop preferences, private buses, local sample data and two virtual outputs. Native captures of Settings, a running nested COSMIC desktop and controlled renderer samples are identified in [the screenshot gallery](screenshots/atelier/README.md#capture-notes). The tests used the locked dependency graph and Rust 1.93.0. The scores above are my own design review.

### End-to-end checks

| What I checked | Result |
| --- | --- |
| Resize and return | I visited 39 destinations in one running process, resizing to 1280 × 800, 820 × 600, 1032 × 726, 820 × 600 and 1280 × 800 at each stop. All 195 changes completed. I captured both end sizes on every page. The Halcyon preferences matched byte for byte. The desktop settings and saved setup were also unchanged. |
| Apply, restart and undo | Four starters kept the user's arrangement on a nested COSMIC desktop. The personal Sea Glass look survived a restart. Each Undo restored the previous preferences and all 24 tracked native files. See [the running desktop](screenshots/atelier/README.md#four-looks-on-the-same-desktop). |
| Glass and previews | Sixteen tests passed on each of the two Vulkan devices, AMD integrated graphics and an NVIDIA RTX 3050 Laptop GPU. For the Prism reference pictures the mean absolute difference between devices was 0.006% on dark and 0.014% on light, relative to the full channel range. The four cover images and six glass samples reproduced byte for byte. |
| Activity island | Opening Music, returning to Activities, starting a timer and returning to Music worked on the Islands host. A private folder produced in-progress and completion events for both Firefox and Chromium filename conventions. A separate fullscreen test initialized and cancelled its private COSMIC connection. |
| Music | A synthetic tone on a private PipeWire null output reached the visualizer. Cancelling the subscription released the capture process. This test used no microphone or physical output. |
| Preferences at rest | In one 30.5-second sample, with Clock, paused Music and Prism enabled, the widgets used 0.09 CPU seconds and Settings on Home used 0.18. The preference file timestamp stayed unchanged. In a separate 60-second sample, the transfer listener recorded no CPU ticks, voluntary context switches or reports. These short process samples exclude compositor costs. |
| Weather effects | The same shader file also handles rain, snow, fog and clouds. On the AMD adapter I ran 35 cases with cached backgrounds. The highest 95th-percentile GPU time across the cases was 5.71 ms. This check covers the animated weather passes. It excludes the compositor and does not measure power use. |

### Build and regression checks

The optimized app built with the locked dependencies. **2,559 app tests passed with zero failures** in 757 seconds. The standard run left 40 checks out. Compiler warnings remain. None of the 25 app warnings or 13 test warnings pointed at a line added during this pass.

- The Islands core passed 12 checks. The two JavaScript suites passed 97 checks. Across the Python helper and packaging suites, 511 checks passed and 18 were skipped. This count uses the 96-test run with the compiled binary available.
- I ran 23 of the 40 opt-in checks separately, including renderer diagnostics, the four builder probes, the glass and cover captures, folder and transfer listeners, private fullscreen monitoring, icon generation and the weather benchmark. The four starter palettes also rendered at 1366 × 768 and 1920 × 1080. These diagnostics overlap with the groups above.
- Desktop metadata validation passed with one AppStream advisory. The development Debian package passed its checksum and contained all four starter wallpapers, all ten embedded previews, the app and dock binaries, the launcher entries and the app and dock license bundles. The license tools reported upstream metadata warnings. I used the already built dock binary after checking that it matched the installed one byte for byte, with the corresponding dock notices. This was a local package check without signing, system installation or update enrollment.

### First launch from the extracted package

I ran the binary from the unpacked development package with a clean profile and the packaged wallpapers. Each of the four starters got two runs. **Keep mine** left the dock and panel files alone. **Use look and edit** changed only the background mode and opacity of each bar. The actual saved wallpaper, widget family, accent and lens agreed with the selected starter. Each of the eight runs ended with Undo and a check for leftover desktop preferences.

| Starter | Widget surface | Native bar color mode | Panel opacity | Dock opacity |
| --- | --- | --- | ---: | ---: |
| Violet Hour | Prism | Dark | 82% | 72% |
| Racing Orange | Smoked | Dark | 82% | 70% |
| Tidal Jade | Frosted | Dark | 81% | 72% |
| Dune Paper | Paper without a lens | Light | 92% | 88% |

The saved native mode picks a surface from the relevant COSMIC palette. Choosing a look may also change the palette itself. **Keep mine** preserves the bar settings, so a bar following system colors can still look different.

### Repeat the main checks

Run these from the project root with the pinned dependencies cached. Use a Vulkan driver available on the test machine. The software reference run used Mesa’s Vulkan CPU driver. The [earlier checklist](DESKTOP-EXPERIENCE.md#reproduce-the-main-checks) covers the optional renderer diagnostics.

```sh
cargo +1.93.0 build --release --locked --offline
HALCYON_RAIN_GPU_TEST=1 WGPU_BACKEND=vulkan cargo +1.93.0 test --release --locked --offline -- --test-threads=1
cargo +1.93.0 test --locked --offline --manifest-path companion/dock-islands-core/Cargo.toml
```

For the interactive checks, use a disposable desktop with two displays. Start with empty settings, pick a starter, try each dock choice and close setup after Undo. Resume from Changes, switch to the second screen, move the selected widgets there and check that nothing moves until Apply. Undo and compare the original desktop files. Then create a personal look, save it, quit Settings, reopen the look and apply just one part.

### What still needs a real user or machine

A private bus simulated sleep, lock and battery events. Virtual outputs covered multiple resolutions, scale changes and assigning widgets. A physical monitor disconnect, real suspend, a live account connection and a sign-out to switch the installed panel host were outside this run. A first-time user test would tell us whether people recognize **Keep mine**, find **Create a look…** and understand which surfaces change immediately.
