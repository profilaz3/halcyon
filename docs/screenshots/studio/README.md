# Eight desktop themes for COSMIC

[Using Settings](../../DEVELOPMENT.md#getting-started) · [Making a look](../../HANDCRAFTED-LOOKS.md) · [Earlier design review](../../DESIGN-AUDIT.md) · [Wallpaper sources](../../brand/wallpapers/studio-prompts.md)

## Try one with your layout

On **Home**, pick a picture under **Try a look**. You can switch between all eight while the original desktop stays in place. **Hold to compare** shows the original. **Show windows** adds example windows if you want to judge their colors too.

Select **Review changes**. Uncheck anything you want to keep, such as your wallpaper or dock. Applying a complete theme changes the wallpaper, widget style, appearance colors and the two bars. The bars keep their shape, location, visibility, applets and pins. An Activity island that follows the panel takes its colors. An explicitly dark island keeps its own surface.

![Blue Orbit in Review with five choices beside the current layout](review.png)

Use **Changes → Undo** to restore the previous desktop. For a starting point of your own, open **Appearance → Edit theme**. The four pictures beside it lead straight to a theme review.

![The Appearance screen with Edit theme, four theme pictures, and tools for materials, colors, wallpaper and weather](appearance.png)

On first launch, **My current desktop** is selected. The **Desktop themes** group changes colors and backgrounds without rearranging widgets. The three setups in the top row offer different widget layouts. Scroll down for more setups. The next step keeps the dock and panel as they are unless you choose **Match theme colors** or edit them yourself.

![The first step showing the current desktop, three setups and eight desktop themes](first-launch.png)

## Four new themes on one desktop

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

The [other four themes](../atelier/README.md#four-looks-on-the-same-desktop) are Racing Orange, Tidal Jade, Dune Paper and Violet Hour. Their existing profiles remain available. Racing Orange now keeps its orange icons in Weather. A warning or low battery can still use the theme's warning color.

## How these were checked

These are captures of the native development build. The four backgrounds are original generated artwork. The UI comes from the app and COSMIC. The [wallpaper record](../../brand/wallpapers/studio-prompts.md) includes the source resolution, export settings and prompts.

- The desktop ran in a private nested COSMIC 1.12 session on Pop!_OS 24.04. A separate output held Settings. The session used the installed Islands panel, eight dock icons, Clock and Music. An isolated local media player supplied **Blue Hour** by **Mira Vale** and the test setup supplied power data. No personal files or playback history appear in the screenshots.
- Each theme went through Preview, Review, Apply and Undo. Preview left the configuration untouched. Only background and opacity changed in each bar's settings. Undo restored the widget configuration and the compared COSMIC files byte for byte. Changing battery and clock state was excluded from the file comparison.
- First launch was also checked with the app and wallpapers extracted from the development package. **Keep mine** left both bars untouched. With **Match theme colors**, Blue Orbit set the dock to 76% opacity and the panel to 83%. Undo setup removed both changes.
- The automated theme checks exercise all 56 ordered switches between distinct themes. Switching from crystal to porcelain also ran on the desktop, followed by Undo.
- On both the stock panel and the Islands host, geometry edits were checked separately from colors. The stock panel uses the COSMIC 1.12 [optional padding and radius overrides](https://github.com/pop-os/cosmic-panel/blob/5e11c96/cosmic-panel-config/src/panel_config.rs#L440-L449). Opening Settings leaves the existing values alone.
- Glass and weather effects were tested on AMD and NVIDIA Vulkan drivers. The checks include rounded corners, light and dark backgrounds and paused effects.
- A native walkthrough resized 39 Settings pages from 1280 × 800 down to 820 × 600, through 1032 × 726 and back. First launch and Appearance also received checks at 820 × 552. Moving the Activity island away from the center moved its preview and click target together.
- [Islands startup compatibility](../../COMPATIBILITY.md#supported-family-startup) covers the installed host's probe and the policy for new Pop!_OS bundles. A complete sign-out and sign-in on physical hardware remains unverified.

## Design review

These ratings are a design review of the tested workflows. They reflect visual hierarchy, clarity, predictability and recovery. No user study was performed.

| Workflow | Score out of 10 | What worked and what remains |
| --- | ---: | --- |
| First launch | 9 | The current desktop, setups and themes have separate roles. At minimum height, the art and names fit but the extra material descriptions are hidden. |
| Comparing themes | 9.5 | The user's layout stays visible, sample windows are optional and Review lets people keep individual parts. Miniatures still simplify live applet content. |
| Personalizing a theme | 9 | Four distinct styles are one click from Appearance. Home carries all eight. Choosing a starting theme and fine-tuning it still happen on different screens. |
| Applying and recovering | 9 | Repeated theme changes preserve layout and a single Undo restores the previous look. Switching the panel host itself is a separate sign-in operation. |
