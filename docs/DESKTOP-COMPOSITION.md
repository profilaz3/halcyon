# Desktop composition

A layout should still work with a window open. Start with the usable desktop after the panel and dock reserve space. Keep related cards on one edge, leave the middle available and let the wallpaper decide which edge to use.

## What people build

- A [Cinnamon desktop on r/unixporn](https://www.reddit.com/r/unixporn/comments/1paydwx/cinnamon_first_rice/) puts calendar and weather on the left, with Conky on the right. Its author describes having to realign a visualizer by hand after login. Use repeatable anchors.
- [Kescher’s Conky setup](https://github.com/kescherCode/conky-config) groups related information by side. The [right column](https://github.com/kescherCode/conky-config/blob/master/rightside.conf) anchors at the middle right with an explicit inset. The [Conky quick start](https://conky.cc/documents/quick-start) illustrates an upper-right anchor.
- [Eww’s window geometry](https://elkowar.github.io/eww/configuration.html) combines an anchor with pixel or percentage offsets. This lets a column follow the edge when the work area changes size.
- [Waybar’s fixed-center option](https://man.archlinux.org/man/waybar.5.en) keeps a block centered on the bar when space permits. Halcyon can use the existing Together layout to center a group of separate pills.

These examples suggest useful patterns. They do not measure how common a layout is. Centering the panel group is a preference for these themes.

## Choosing a side

| Theme | Usual placement | Suggested widgets |
| --- | --- | --- |
| Halcyon | Right column | Music, System monitor, Notes |
| Sunwake | Left, above the midpoint | Clock, Calendar |
| Folio | Middle right | Notes, Focus timer |
| B Side | Lower right | Clock, Music |
| Treeline | Upper right | System monitor, Devices |
| Eclipse | Upper left | Clock |
| Blue Orbit | Middle left | Music |
| Rose Silk | Left, above the midpoint | Calendar |
| Inkstone | Middle left | Clock |
| Lemon Coast | Upper left | Weather |
| Racing Orange | Upper left | Weather |
| Tidal Jade | Right, below the midpoint | Clock |
| Dune Paper | Right, above the midpoint | Calendar |
| Violet Hour | Right, above the midpoint | Music |

## How the choice works

On **Looks**, **Keep my layout** is the default. **Use the full look** selects **Widgets** and **Bar shapes** together. Choose either part independently. A widget arrangement can replace positions on all saved displays, so check the preview before applying it. Hidden widgets stay hidden.

With **Bar shapes** selected, the included horizontal bars float. On a system with Islands available, the panel groups sit together in the center. Display-specific overrides, spacing and applet order stay intact. Unchecking **Panel** keeps the current panel. [Turning on Islands](DISTRIBUTION.md#the-islands-panel) is a separate choice. Side bars stay on their existing edges. With the Islands panel running, maximizing a window keeps the corners, margins and gaps of both bars. Fullscreen apps can still hide the bars.

Scheduled changes use the original theme and keep the existing arrangement. An explicit save or export of a matched look includes the staged layout. **Undo** restores the previous widgets and bars.

### First-run layout choice

In setup, a look gives what its picture shows: widgets, dock and panel. **Keep my layout** is the exception, offered once below the gallery. It takes only the colors and wallpaper, and it stays ticked while someone tries other looks. Widgets or bar shapes chosen by hand are kept when the look changes. The optional `keep_before_cover` field in the setup draft remembers the prior bar choice, which **Keep my layout** restores. A saved widget choice alone cannot establish consent to change a panel, so drafts without the field keep the bars they had. Editing a pictured arrangement [keeps its remaining widget positions](adr/0040-editable-setup-layouts.md).

## Fitting the work area

Use [one placement function](../src/settings/profiles/signature.rs) for the gallery, first launch, Review and Apply. Start with a side column and scale the outside margin between 24 and 48 logical pixels. Switch to a row on short screens when stacking the cards would shrink one below its minimum height. Check the clock alignment as well as its outer rectangle.

Fit the widgets to the space the proposed bars will leave. For a measured work area, allow only for extra space the new bars take. For example, on a 1280 × 800 screen, a 36-pixel panel and a 68-pixel dock leave 696 pixels. Floating them at 40 and 73 pixels leaves 687. Encoding the earlier height can move a whole card sideways when the layout engine enforces its gap.

## Checking a layout

Try the [theme walkthrough](screenshots/presets/README.md) on a laptop, a wide display, a short work area and a portrait display. Check a populated desktop, an idle one and the window overlay in Review. Open a real window and check which widgets remain readable. Test **Undo** after applying a layout and make sure the next theme preview starts from the restored desktop.

Test upgrades with the [0.8.5 samples](../src/desktop/profiles/testdata/v085/README.md). A setup that moves a bar to the side needs a separate check. In **Spine**, **Keep my panel** leaves the panel out of Apply. **Apply with a side panel** moves it to the left and turns off floating groups for that bar. Both choices preserve the Islands registration and the saved group layout.

For example, a centered 1024 × 768 COSMIC Files window on a 1920 × 1080 desktop covers the first 13 pixels of a 415-pixel right column with a 46-pixel inset. Limiting the wide-screen column to 20% of the work area brings its width to 384 and leaves an 18-pixel gap. [See Treeline with Files open](screenshots/presets/treeline-files.png). The panel and dock still reserve their usual space. A maximized window may cover the widgets.
