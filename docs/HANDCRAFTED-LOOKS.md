# Adding a handcrafted look

Halcyon's built-in looks come from two places: a few looks written in code
(`src/desktop/profiles/presets.rs`) and handcrafted looks shipped as data
files in `resources/looks/`. Adding a look of the second kind needs no code.
You make it in the Look studio, export it, drop the file in, and build.

If a theme also needs an optional widget arrangement, see
[Desktop composition](DESKTOP-COMPOSITION.md) for placement, panel grouping and
the screen sizes to check. A theme file alone keeps the user's layout.

## 1. Make a look in Look studio

1. Open **Looks → Appearance → Edit theme → Create a look…** to start from your desktop.
   **Resume look** takes you back to unfinished work. For a blank canvas,
   open **Looks → All looks → Create a look… → A blank look**.
   To adapt a built-in desktop setup, open it and choose
   **Make a look from this…**.
2. Choose a wallpaper, colors and a widget style. Open **Glass & weather**
   to try a finish. **Prism** bends the wallpaper along the edges of the
   widgets. A personal finish on a widget still takes priority.
3. Choose **Match bars to widgets** to coordinate the dock and panel with
   the light or dark tone of the widgets. This also adjusts their opacity.
   The exact colors come from the COSMIC palettes. Open **Panel** to group
   the existing applets with **Use Islands** on a compatible host.
4. Check the preview. For a look that leaves other people's arrangements
   alone, start blank and leave **Widget layout** out. **From my desktop**
   includes the selected part. **Skip this part** leaves it out.
5. Enter a name and short description. **Save to my looks** keeps a copy
   in **Your looks** without changing the desktop. To try it now, use
   **Review and apply…**, check the included parts and confirm. Undo puts
   back the previous setup.

The [Sea Glass walkthrough](screenshots/atelier/README.md#build-your-own-look)
shows a saved look in the library, its review and the running desktop.
For personal use you can stop here. The next sections cover adding a look
to a build of Halcyon.

### Icons: theme, shape and folders

The Icons picker offers three kinds of choice, each drawn as a row of
sample icons:

- **Icon theme**: the base theme, for example Cosmic or Pop.
- **App icon shape**: Original, Circle, Squircle or Rounded square. App
  icons are redrawn in that shape.
- **Folders**: Accent folders (folders take the look's accent color) or
  Theme folders (the theme's own).

Each choice changes only that setting and keeps the other two. A look that
sets no shape or folder choice leaves the desktop's as they are, and so do
looks saved before format version 22.

Halcyon draws shaped icons into a theme of its own (`Halcyon-Shaped`). That
name is never saved: capture, saved looks, exports and Make built-in record
the base theme plus the shape and folder choice, so the look works on any
computer. Applying the look builds the shaped theme there, and Undo puts the
previous theme, shape and folders back. A look saved by an older version
that names `Halcyon-Shaped` applies its base theme.

In the parts review, the shape and folders belong to **Appearance**, with
the icon theme. Leaving Appearance out keeps the desktop's theme, shape and
folders, and the preview shows them.

## 2. Make it built-in

Open the studio's ⋯ menu and choose one of:

- **Make built-in** writes `$XDG_DATA_HOME/halcyon/built-in-looks/<id>.json`
  (usually `~/.local/share/halcyon/built-in-looks/<id>.json`). The studio
  shows the path with a **Copy path** button.
- **Make built-in as a file…** asks where to write it.

The ID is made from the look's name: lowercase letters, digits and single
hyphens, for example "Evening harbor" becomes `evening-harbor`.

A built-in look must look the same on every computer and say nothing about
the one it was made on, so Make built-in:

- refuses a personal wallpaper (your own picture or folder, or a COSMIC
  system picture). It offers **Choose a Halcyon wallpaper**, which opens the
  wallpaper picker on Halcyon's bundled wallpapers. Plain colors and
  gradients are fine.
- leaves out anything local: the display arrangement, per-display
  backgrounds, display-specific island positions, where the look was mixed
  from and who shared it. The studio lists what it left out.
- keeps fonts and icon themes that a default Pop!_OS or COSMIC install
  doesn't have, and says that they fall back to the current ones where they
  are missing. Prefer Open Sans, Fira Sans, Fira Mono or Noto Sans Mono, and
  the Cosmic or Pop icon themes.
- keeps the app icon shape and folder choice. On Cosmic or Pop they need
  nothing installed; Halcyon draws them on the computer that applies the
  look. A look with either is written as format version 22.

Nothing else is written, and your desktop is not touched.

## 3. Ship it

1. Copy the file into `resources/looks/`. The file name is the look's stable
   ID, so keep it: renaming the file later makes it a different look for
   anyone who saved or scheduled it.
2. Build Halcyon. `build.rs` embeds every `resources/looks/<id>.json`, and
   the look appears in the Looks gallery after the code looks.
3. Run the tests. `built_in_looks_plan_cleanly_on_a_default_install` and the
   tests in `src/desktop/profiles/built_in.rs` check every shipped file: it
   parses, it plans on a default install without blocking problems, it uses
   a bundled wallpaper and it carries no personal data.

The build refuses a file whose name isn't a valid ID. The app refuses, and
the tests fail on, a file that:

- doesn't parse as a look,
- takes an ID a code look owns (`halcyon`, `calm`, `evening`, `focus`,
  `paper`, `rose`, `tidal`, `paper-studio`, `carbon`, `rain`, `snow`, `fog`,
  `presentation`, `ridge`, `spine`, `adaptive`) or starts with `adaptive-`,
- carries personal data.

`resources/looks/harbor.json` is a complete example.

### Offering a look on the first page

**Looks**, the page Settings opens on, shows a selection of looks that preserve the existing layout.
Use [Blue Orbit](../resources/looks/blue-orbit.json) as a reference. Choose
the wallpaper, widget finish, appearance and the two bars. Limit each bar
to background and opacity. Leave applets, edges, widget positions, weather
locations and shortcuts with the person who set them up.

The display order lives in [STARTER_THEMES](../src/desktop/profiles/presets.rs).
The first entry is the wide Halcyon card. The older `halcyon` ID still means
Everyday. The violet wing uses `halcyon-wing`. The command line, Edge menu
and Time of day [share a catalog](../src/automation/mod.rs) that names it
**Halcyon Wing** so existing `halcyon --look halcyon` shortcuts still open
Everyday. Every theme in this collection also needs an
[optional arrangement](../src/settings/profiles/signature.rs). Keep suggested
positions in that planner so automatic changes only restyle the desktop.
Test each arrangement in Review and first-run setup, including a short
screen, portrait mode and a saved draft. See [five worked
examples](screenshots/presets/README.md).

Give each wallpaper a quiet area for text, a thumbnail and a light or dark
classification. Check the latter against the real image. Use the
[native cover renderer](../src/settings/view/profiles/cover_capture.rs)
to draw the arrangement. Keep sample content and pins inside the example.
**Keep my layout** should show the user’s arrangement. **Use the full look**
should preview the proposed widgets and shapes with the user’s applets.
Test the result with Islands both on and off.

Check a light to dark switch and its reverse. Try a finish with a lens
followed by a solid one. Apply, then use Changes to undo. Check that the
original materials and bar geometry come back. See the [desktop captures
and checks](screenshots/studio/README.md).

## Editing a shipped look

Select it on Looks and choose **Edit a copy in studio…**. Change what you
like, keep the name (so the ID stays the same), choose **Make built-in** and
copy the new file over the old one in `resources/looks/`.

## Adding a ready-made theme

A theme holds the appearance part of a look. It includes a widget style,
its colors, dock and panel settings and the COSMIC light and dark palettes.
Built-in themes ship as data files in `resources/themes/` and appear under
**Looks → Appearance → Edit theme → Color palettes**. Choosing one applies the saved
colors and bar settings.

1. Choose the style, colors, mode, dock and panel settings you want.
   Go to **Looks → Appearance → Edit theme** and select **Save current style…** under
   **Your saved styles**. Saved themes are files in
   `$XDG_DATA_HOME/halcyon/profiles/`.
2. Copy it to `resources/themes/<id>.json`. The file name is the theme's
   stable ID (lowercase letters, digits and single hyphens); the app knows
   it as `theme-<id>`, so it can't take a style's name such as `soft`.
3. Edit the copy:
   - Add a short `"description"` (it shows under the tile, so keep it to a
     few words). Descriptions require `"version"` 21 or later. Keep a
     higher version if the saved file already uses one.
   - Under `widget_style.appearance`, set `"color_policy"` to `"custom"`
     and `"wallpaper_colors"` to `false`. Built-in themes use a fixed color
     so they look consistent across desktops.
   - Remove `"wallpaper_light"`. It describes the wallpaper of the computer
     the theme was saved on.
4. Build and run the tests. The tests in `src/desktop/profiles/themes.rs`
   check every file: it parses, it holds appearance only, it chooses a
   style, colors, the dock and the panel, it has no wallpaper and keeps its
   own color. `ready_made_themes_apply_exactly_as_saved_in_both_modes`
   applies each listed theme to a test desktop and compares the result with
   the saved file in `src/desktop/profiles/testdata/saved-themes/`; add the
   saved file there and to `SAVED` when you add a theme.

To give a theme its whole mood (a wallpaper, weather, a clock), also ship a
look with the same name that uses the theme's dock, panel, colors and widget
style. `resources/looks/rainy-lake.json` and `deep-purple.json` go with the
Rainy Lake and Deep Purple themes.
