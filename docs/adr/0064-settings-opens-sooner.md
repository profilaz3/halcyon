# ADR 0064: Settings opens sooner

## Context

Settings took about 1.6 seconds from the click to its first picture. Marks in
the program showed where the time went, and most of it was the same work done
several times:

- the text library opened every installed font again for each text style, and the
  icon renderer looked through all fonts a second time: the first layout took
  about 215 ms;
- the settings of the dock, the panel and the look were read key by key, walking
  to the same folders for each key. This happened again whenever the window got
  the focus, twice each time;
- the row of looks decoded every large cover to draw it 140 pixels wide;
- the picture of the desktop searched the icon theme for the same icon once for
  every size it was drawn at.

## Decision

**Look once, keep the answer.** Fonts, settings folders and icons are looked up
once and the result is reused.

- `vendor/cosmic-text` keeps the weights each font can take, and
  `vendor/iced_wgpu` uses the fonts the text already loaded. Both are copies of
  the locked source with one change each, like `vendor/iced_core`.
- `DesktopStore::load` opens and lists each settings folder once for all the keys
  asked for. What it returns is the same: the user's value, and the default of the
  first layer that has one.
- The quick look at the Islands panel on focus refreshes the pages only when it
  found something new. The full check that follows is unchanged.
- The icons in the picture of the dock and the panel are searched at one size, on
  a thread of their own, while the graphics start.

**Prepare pictures at the size they are drawn.** The build makes small covers
ready to draw for tiles up to 200 pixels wide, and 1280 × 720 wallpapers for the
previews of shared looks. Those previews used the full wallpapers built into the
program, and ten newer wallpapers were missing there.

## Alternatives

- **Show an empty window at once and fill it later.** The window would appear
  sooner and then jump. The work would still be done twice.
- **Keep Settings running in the background.** It would open at once, and cost
  memory all day for a window that is open for minutes.
- **Decode the covers on other threads.** The row of looks would first be empty.
  Pictures prepared by the build need no decoding at all.
- **Wait for the two libraries to change.** Nothing here depends on Halcyon, so
  both changes can go upstream. Until then every start pays for them.

## Consequences

- On the same computer the first picture comes after about 1.15 seconds instead
  of 1.6, the first layout takes 8 ms instead of 215, and a refresh on focus reads
  the settings once, in about 10 ms, instead of twice in 24 to 30 ms each. These
  times are from a test session inside another desktop, which alone takes about
  450 ms of the total; the graphics driver takes another 180 ms.
- The program stays about as large as it was: the smaller wallpapers for shared
  previews save 6 MB and the small covers add 5 MB.
- Two more library copies have to be updated together with libcosmic.
  `HALCYON-PATCH.md` in each says what was changed and when to drop it.
- The prepared pictures are close to the 16 MB the build allows for them. The next
  addition has to replace something or raise the limit on purpose.
