# Nine desktop themes for COSMIC

[All 14 themes](../README.md) · [Five more layouts](../presets/README.md)

These captures document an earlier version of Settings. The [current first-launch chooser](../README.md#first-launch) offers **Keep my layout** and **Use the full look**.

[Using Settings](../../DEVELOPMENT.md#getting-started) · [Making a look](../../HANDCRAFTED-LOOKS.md) · [Earlier design review](../../DESIGN-AUDIT.md) · [Wallpaper sources](../../brand/wallpapers/studio-prompts.md)

## Halcyon

![Halcyon with a folded violet wing, the Music player, System monitor and Notes on dark glass, and the Islands panel and dock](halcyon.png)

The [GitHub illustration](../../presentation/070-readme/hero-graphic.png) inspired this theme. Its [wallpaper](../../../assets/wallpapers/halcyon-wing.jpg) leaves room for icons on the left. The widgets use Crystal glass with a lilac accent. The dock and panel use a dark surface at 76% and 84% opacity. Existing Islands follow the bar colors. The theme leaves your panel host and applets in place.

### Keep your own widgets

On **Home**, choose **Halcyon → Keep my layout**. Leave **Widgets** unchecked to keep your current widgets and their positions. The [starting desktop](halcyon-before.png) had a single clock and eight pinned applications.

![Halcyon with only the original clock at the top left](halcyon-clock.png)

### Use the three cards

Choose **Match cover**. The preview now shows **Music**, **System** and **Notes**. Leave **Panel** selected to center enabled panel Islands. **Apply with widgets** replaces the visible arrangement. It preserves the contents of your notes. Use **Changes → Undo** to restore the previous desktop. Music appears when a compatible player has a track loaded. The song and notes shown here are examples.

![Review showing the optional Widget layout and the centered panel Islands](halcyon-review.png)

The cards stack at the right edge. Short desktops use two rows if the stack would make a card too small. Choose **Keep my layout** to keep your widget and Island positions. [How the layout works](../../DESKTOP-COMPOSITION.md)

[Compact desktop, 820 × 552](halcyon-compact.png) · [Portrait desktop, 900 × 1440](halcyon-portrait.png) · [Home preview](halcyon-home.png) · [Wallpaper source and dimensions](../../brand/wallpapers/halcyon-wing.md)

### Set it up on first launch

From the [welcome screen](../098/welcome.png), choose **Choose a look → Halcyon → Use the full look**. Adjust the bars and widgets in the next steps. Music appears once a track is loaded.

[0.9.0 welcome](../090/welcome.png) · [Earlier welcome](halcyon-welcome.png) · [Earlier widget selection](halcyon-setup.png)

## Try one with your layout

On **Home**, pick a picture under **Try a look**. You can preview all 14 themes while the original desktop stays in place. **Now** shows the original. **Show windows** adds example windows if you want to judge their colors too.

Under **Parts to apply**, uncheck anything you want to keep, such as your wallpaper or dock. Applying a complete theme changes the wallpaper, widget style, appearance colors and the two bars. Choose **Keep my layout** to keep the current bar shapes, applets and pins. An Activity island that follows the panel takes its colors. An explicitly dark island keeps its own surface.

![Blue Orbit in Review with five choices beside the current layout](review.png)

Use **Changes → Undo** to restore the previous desktop. For a starting point of your own, open **Appearance → Edit theme**. The six pictures beside it lead straight to a theme review.

Halcyon follows your choice of [light](halcyon-light.png) or [dark](appearance.png) mode for Settings. Light mode pairs soft violet surfaces with dark lettering. The widgets keep their dark glass in both modes.

![Appearance with Edit theme, six theme pictures and tools for materials, colors, wallpaper and weather](appearance.png)

[Earlier first-launch screen](first-launch.png) · [Current theme chooser](../090/themes.png)

## Four more themes on one desktop

Each screenshot shows the running desktop at 1440 × 900. Look at the clock, the music controls, the three panel groups and the dock. Their positions stay fixed.

### Blue Orbit

A cobalt arc leaves space for a light clock and a translucent crystal music player. The active control and progress line use an ice blue accent.

![Blue Orbit with a blue crystal arc, dark bars and a transparent player](blue-orbit.png)

### Rose Silk

Frost softens the fabric under the player. Raspberry controls and dark text stand out on a pale rose surface.

![Rose Silk with pink folds, a dark clock and a frosted music player](rose-silk.png)

### Inkstone

Silver controls and a smoked surface keep the music player legible over the fog. The moon and pine sit clear of the clock.

![Inkstone with layered monochrome mountains, a pine and a dark player](inkstone.png)

### Lemon Coast

A solid porcelain player covers the busy water beneath it. The clock uses dark ink on an open sky.

![Lemon Coast with a turquoise bay, lemons, a white player and pale bars](lemon-coast.png)

The [four earlier themes](../atelier/README.md#four-looks-on-the-same-desktop) are Racing Orange, Tidal Jade, Dune Paper and Violet Hour. Their existing profiles remain available. Racing Orange now keeps its orange icons in Weather. A warning or low battery can still use the theme's warning color.

## How these were checked

These are captures of the native development build. The violet wing was adapted from the GitHub hero with OpenAI image generation. The four other backgrounds shown here came from text prompts. The UI comes from the app and COSMIC. See the [wing artwork](../../brand/wallpapers/halcyon-wing.md) and the [other wallpapers](../../brand/wallpapers/studio-prompts.md) for source resolutions, export settings and prompts.

- The desktop ran in a private nested COSMIC 1.12 session on Pop!_OS 24.04. A separate output held Settings. The session used the installed Islands panel and eight dock icons. The Halcyon comparison started with Clock, then applied the optional three cards. The other theme comparisons used Clock and Music. An isolated player supplied **Velvet Static** and **Blue Hour** by **Mira Vale**. The test setup supplied power data. No personal files or playback history appear in the screenshots.
- The five themes shown on the live desktop went through Preview, Review, Apply and Undo. Preview left the configuration untouched. The themes changed bar backgrounds and opacity. Selecting the optional Halcyon layout with Panel included also centered the panel Islands. Undo restored the desktop choices and the compared COSMIC files byte for byte. Changing battery and clock state was excluded from the file comparison.
- First launch was also checked with the app and wallpapers extracted from the development package. **Keep mine** left both bars untouched. With **Match theme colors**, Blue Orbit set the dock to 76% opacity and the panel to 83%. Undo setup removed both changes.
- In a clean private home, the Halcyon wizard saved the three widget positions on the selected display. Undo restored the original widgets, positions and COSMIC settings. Only the widget design file’s format version advanced, from 1 to 5, to support the glass finish. The test session had no systemd user manager, so the widget process was started directly from the extracted package. With no player, System and Notes appeared. Loading a track brought Music into the space above them.
- The Halcyon layout was checked with both a landscape display and a portrait display. On the compact desktop, the bars left an 820 × 437 work area. Music had a 324 × 145 viewport and a 16-pixel gap above the two lower cards. The setup tests also cover two outputs of different orientations and restore the previous display assignments and sizes.
- The automated theme checks exercise all 182 ordered switches between the 14 distinct themes. Switching from crystal to porcelain also ran on the desktop, followed by Undo.
- On both the stock panel and the Islands host, geometry edits were checked separately from colors. The stock panel uses the COSMIC 1.12 [optional padding and radius overrides](https://github.com/pop-os/cosmic-panel/blob/5e11c96/cosmic-panel-config/src/panel_config.rs#L440-L449). Opening Settings leaves the existing values alone.
- Glass and weather effects were tested on AMD and NVIDIA Vulkan drivers. The checks include rounded corners, light and dark backgrounds and paused effects.
- A native walkthrough resized 39 Settings pages from 1280 × 800 down to 820 × 600, through 1032 × 726 and back. First launch and Appearance also received checks at 820 × 552. Moving the Activity island away from the center moved its preview and click target together.
- [Islands startup compatibility](../../COMPATIBILITY.md#supported-family-startup) covers the installed host's probe and the policy for new Pop!_OS bundles. A complete sign-out and sign-in on physical hardware remains unverified.

## Design review

These ratings come from the original nine-theme design review. They reflect visual hierarchy, clarity, predictability and recovery. No user study was performed.

| Workflow | Score out of 10 | What worked and what remains |
| --- | ---: | --- |
| First launch | 9 | The current desktop, setups and themes have separate roles. At minimum height, the art and names fit but the extra material descriptions are hidden. |
| Comparing themes | 9.5 | The user's layout stays visible, sample windows are optional and Review lets people keep individual parts. Miniatures still simplify live applet content. |
| Personalizing a theme | 9 | Appearance offers direct shortcuts. Home carries the full collection. Choosing a starting theme and fine-tuning it still happen on different screens. |
| Applying and recovering | 9 | Repeated theme changes preserve layout and a single Undo restores the previous look. Switching the panel host itself is a separate sign-in operation. |
