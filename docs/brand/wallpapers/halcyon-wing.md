# Halcyon wing

The [GitHub hero](../../presentation/070-readme/hero-graphic.png) provided the artwork for the [Halcyon desktop theme](../../../resources/looks/halcyon-wing.json). OpenAI image generation in Codex reconstructed the background behind the lettering, cards and bars on 15 December 2026. The generated PNG measured 1672 × 941 pixels. We scaled it with Lanczos, center cropped to 3840 × 2160, and encoded a 4:4:4 JPEG at quality 95. The supplied UHD image is an upscale.

- [Desktop wallpaper](../../../assets/wallpapers/halcyon-wing.jpg) · 3840 × 2160
- [First launch](../../../assets/previews/halcyon-wing-welcome.jpg) · 1440 × 810
- [Wallpaper thumbnail](../../../assets/previews/halcyon-wing-thumb.png) · 320 × 180
- [Theme cover](../../../assets/previews/halcyon-wing-cover.jpg) · 960 × 540

The [cover renderer](../../../src/settings/view/profiles/cover_capture.rs) draws Music, System, Notes and example bars with Halcyon's native widgets. These elements remain independent of the wallpaper. The [walkthrough](../../screenshots/studio/README.md) shows the running desktop.

## Image editing prompt

> Edit the supplied Halcyon hero artwork into its pristine original desktop wallpaper. Inpaint away every overlaid element, keeping the artwork of the wing itself. Return one clean full-bleed 16:9 landscape wallpaper at maximum resolution, ideally 3840 by 2160. No app icon, letters, text, digits, words, labels, widgets, player, statistics, checkboxes, pills, interface, border, logo, square shapes or shadows of removed items anywhere. On the left where lettering used to be, continue the nearly black midnight indigo negative space, softly graded, very calm and dark, leaving room for future desktop use. On the right, reconstruct the underlying luminous sculptural folded violet wing wherever obscured. Keep the composition and scale exactly like the supplied image. Preserve the pointed overlapping translucent curved feather tips with lilac edges near the top, the broad graceful sweep wrapping around bottom right, and the slender warm champagne-to-peach glint on that lower rim. Continue the inner folds naturally under the removed panels, with rich deep navy shadows and restrained glowing violet edge light. Unbroken curves, satin-like subtle directional microtexture, dimensional, exquisite lighting and smooth gradients. Same black-blue, iris, periwinkle, lavender and touch of warm peach palette. Maintain the dark open left third and the flowing ribbon at the lower left edge of the wing. No literal bird, extra objects or additional decoration. Wallpaper only.

The artwork is available under GPL-3.0-or-later. See the [asset register](../../../ASSETS.md).
