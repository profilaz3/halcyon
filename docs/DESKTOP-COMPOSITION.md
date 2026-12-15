# Desktop composition

A layout should still work with a window open. Start with the usable desktop after the panel and dock reserve space. Keep related cards on one edge, leave the middle available and let the wallpaper decide which edge to use.

## What people build

- A [Cinnamon desktop on r/unixporn](https://www.reddit.com/r/unixporn/comments/1paydwx/cinnamon_first_rice/) puts calendar and weather on the left, with Conky on the right. Its author describes having to realign a visualizer by hand after login. Use repeatable anchors.
- [Kescher’s Conky setup](https://github.com/kescherCode/conky-config) groups related information by side. The [right column](https://github.com/kescherCode/conky-config/blob/master/rightside.conf) anchors at the middle right with an explicit inset. The [Conky quick start](https://conky.cc/documents/quick-start) illustrates an upper-right anchor.
- [Eww’s window geometry](https://elkowar.github.io/eww/configuration.html) combines an anchor with pixel or percentage offsets. This lets a column follow the edge when the work area changes size.
- [Waybar’s fixed-center option](https://man.archlinux.org/man/waybar.5.en) keeps a block centered on the bar when space permits. Halcyon can use the existing Together layout to center a group of separate pills.

These examples suggest useful patterns. They do not measure how common a layout is. Centering the panel group is a preference for these themes.

## Choosing a side

| Theme | Anchor | What stays visible |
| --- | --- | --- |
| Sunwake | Left, above the midpoint | The sunrise and the sailboat to the right |
| Folio | Middle right | The folded paper on the left and the working space in the middle |
| B Side | Lower right | The record label above the player |
| Treeline | Upper right | The lit peaks and the valley |
| Eclipse | Upper left | The planet’s horizon |
| Halcyon | Right | The dark space for desktop icons on the left |

## How the choice works

Use [one placement function](../src/settings/profiles/signature.rs) for the gallery, first launch, Review and Apply. Start with a side column and scale its outside margin between 24 and 48 logical pixels. Leave clearance for the bars. Switch to a short row when stacking the cards would shrink one below its minimum height. Check the clock text alignment as well as its outer rectangle.

Selecting both **Widget layout** and **Panel** in Review groups the enabled horizontal panel Islands at the center. With **Panel** unchecked, the theme places the widgets and leaves the panel alone. First launch uses the same rule when someone chooses **Match theme colors** and the named layout.

The portable theme contains no placement instructions, so scheduled changes keep the existing arrangement. Centering keeps the panel host, applets, spacing, dock layout and saved positions. Display-specific arrangements take priority. One Undo restores both widgets and panel.

## Checking a layout

Try the [theme walkthrough](screenshots/presets/README.md) on a laptop, a wide display, a short work area and a portrait display. Check a populated desktop, an idle one and the window overlay in Review. Open a real window and check which widgets remain readable. Test **Undo** after applying a layout and make sure the next theme preview starts from the restored desktop.

For example, a centered 1024 × 768 COSMIC Files window on a 1920 × 1080 desktop covers the first 13 pixels of a 415-pixel right column with a 46-pixel inset. Limiting the wide-screen column to 20% of the work area brings its width to 384 and leaves an 18-pixel gap. [See Treeline with Files open](screenshots/presets/treeline-files.png). The panel and dock still reserve their usual space. A maximized window may cover the widgets.
