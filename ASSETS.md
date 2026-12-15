# Artwork and assets

Where every picture in this repository comes from, and how it may be used.

| Files | What | Origin | License |
|---|---|---|---|
| Racing Orange wallpaper and thumbnail | Orange and graphite motorsport bodywork | Generated for Halcyon with OpenAI image generation from an original text prompt | GPL-3.0-or-later |
| `assets/wallpapers/halcyon-*.jpg`, `assets/previews/halcyon-*-thumb.png`, `assets/looks/*-wallpaper.jpg` | The seven Halcyon wallpapers (night, calm, evening, focus, workbench, paper, rose) | Generated for this project with an AI image model (OpenAI image generation through Codex) from written prompts. Two images were shown to the model as style references only: this project's own welcome art and a third-party app icon. The prompts asked for original landscapes with no content from the references, and none is reproduced | GPL-3.0-or-later, as the rest of the project |
| `assets/wallpapers/halcyon-{rain,snow,fog}.jpg`, `assets/previews/halcyon-{rain,snow,fog}-thumb.png` | The weather setup wallpapers (Rainy evening, First snow, Morning fog) | Generated for this project on 2026-11-05 with the built-in OpenAI image generation tool through Codex (agent gpt-6-astra; the image model is not named by the tool) from written prompts only, at 1672×941, then upscaled to 3840×2160 with ImageMagick (Lanczos, light unsharp). No reference images. [Prompts and measurements](docs/brand/wallpapers/weather-prompts.md) | GPL-3.0-or-later, as the rest of the project |
| `assets/wallpapers/{lavender,amber,teal,ocean,rose,graphite}.jpg`, matching `assets/previews/*-thumb.png` | The six palette wallpapers | Rendered procedurally by `scripts/wallpapers.py` | GPL-3.0-or-later |
| `assets/wizard/welcome.jpg`, `assets/wizard/backdrop.jpg` | Earlier welcome art and setup background | Generated for this project with an AI image model (OpenAI image generation through Codex) from written prompts | GPL-3.0-or-later |
| `docs/brand/halcyon-icon.png` | App icon (kingfisher over calm water) | Generated for this project with an AI image model (OpenAI image generation through Codex). The COSMIC icon set (pop-os/cosmic-icons) was named as a style reference only | GPL-3.0-or-later |
| `docs/presentation/055-readme/*.png` | README illustrations: desktop appearance, widget design, panel layouts, wallpaper effects, audio visualization and scheduled appearances | Generated with the built-in OpenAI image generation tool on 2026-10-31. Project-native captures were used for widget/layout references; effects, panel comparison and schedules used text prompts. [Prompts and provenance](docs/presentation/055-readme/README.md) | GPL-3.0-or-later; third-party app trademarks remain with their owners |
| `assets/looks/*.jpg`, `docs/brand/looks/shipped/*.png`, `docs/brand/wizard/built/*.png` | Look previews and screenshots | Rendered by this project's own code (look render tool and Settings test renderer) over the wallpapers above | GPL-3.0-or-later |
| `assets/wallpapers/{blue-orbit,rose-silk,inkstone,lemon-coast}.jpg`, matching `assets/previews/*-thumb.png` | Studio wallpapers and thumbnails | Original artwork generated for Halcyon with OpenAI image generation from [these text prompts](docs/brand/wallpapers/studio-prompts.md) | GPL-3.0-or-later |
| `assets/wallpapers/halcyon-wing.jpg`, `assets/previews/halcyon-wing-thumb.png`, `assets/previews/halcyon-wing-welcome.jpg` | Halcyon wallpaper, thumbnail and welcome art | Adapted from the GitHub hero with OpenAI image generation. [Source, sizes and prompt](docs/brand/wallpapers/halcyon-wing.md) | GPL-3.0-or-later |
| `assets/wallpapers/{sunwake,folio,b-side,treeline,eclipse}.jpg`, matching `assets/previews/*-thumb.png` | Desktop wallpapers and thumbnails | Generated with OpenAI image generation from [the original prompts](docs/brand/wallpapers/collection-prompts.md) | GPL-3.0-or-later |
| `assets/previews/*-cover.jpg` | Fourteen starter theme cards | [Halcyon’s native cover renderer](src/settings/view/profiles/cover_capture.rs) draws sample widgets and bars over the bundled wallpapers | GPL-3.0-or-later |
| `docs/screenshots/presets/*.png` | [Desktop theme gallery](docs/screenshots/presets/README.md) | Screenshots from a private COSMIC session running Halcyon over the bundled wallpapers. The widget data includes examples. | GPL-3.0-or-later |
| `assets/previews/glass-*.jpg` | The six Widget glass comparisons | The [native pane renderer](src/rain/tests.rs) draws each finish on the same area of Ridge | GPL-3.0-or-later |

The [desktop and Settings walkthrough](docs/screenshots/atelier/README.md)
uses native captures of an isolated desktop and test renders with sample data.
The gallery identifies the compositor, applets and renderers. Third-party app
icons in screenshots retain their respective owners’ rights.

GitHub presentation artwork and native UI compositions in `docs/presentation/`
are also GPL-3.0-or-later. The `docs/screenshots/desktop-*.png` and
`docs/screenshots/settings-*.png` images are unmodified screenshots taken and
provided by the maintainer on 2026-10-23. App icons and media artwork visible
in them retain their respective owners' rights. See the
[source and capture notes](docs/presentation/README.md).

Widget styles name system fonts and fall back when one isn't installed. The clock also ships four typefaces of its own, under the SIL Open Font License: see `THIRD_PARTY.md` and `assets/fonts/clock/`.

Earlier explorations (icon rounds, wallpaper drafts, mockups) and the reference images used for them are not part of the repository.
# Ridge prepared wallpaper

`assets/wallpapers/halcyon-ridge.png` and `assets/depth/halcyon-ridge.png`
were generated for Halcyon with OpenAI image generation on 2026-10-27.
The second image is a prepared foreground mask, not another wallpaper.
Original outputs, prompts and refinement history are retained in
`docs/future-builder/assets/ridge/`. No external photograph, logo or personal
content was used as a reference. Local depth qualification is tracked under FB14.
