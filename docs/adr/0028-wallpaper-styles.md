# Wallpaper styles and widget tint

## Context

A single flat fill loses the character of a wallpaper. People also need to
compare designs without replacing their wallpaper, custom colors, widget
layout, fonts or independent bar settings.

## Decision

Add Ink, Mist, Edge, Orbit, Aurora, Signal, Folio Print, Soda and Air to
the existing style catalog. The family ID `folio` maps to the style preset
`theme-folio`. The starter desktop named Folio keeps its separate identity.
Stable family IDs work in settings, saved looks, workspace choices and
commands. Existing choices keep their meaning, including Soft.

Quick selections keep the current wallpaper. Compare styles lets the user
try the current picture, follow suggested pairings or pin a bundled image.
The button says when the picture will change. A single desktop transaction
applies the choices and a single Undo restores the previous state. Preserve
card overrides, including older unmarked custom values. Only an explicit
request for style defaults resets background, opacity, corners and outline.
Changing dock and panel geometry is a separate choice.

Store `appearance.widget_tint` as a percentage from 0 to 100. The default
of 65 preserves existing colors. It adjusts the amount of color in widget
surfaces and decorations, independently of window tone, opacity and the
chosen accent. Preserve the preference through style changes and use
the existing scalar edit and Undo path.

Use the existing wallpaper analysis to find a second hue and the direction
of light. Only use picture colors when the wallpaper supplies the accent.
Keep derived lighting out of shared looks. Resolve roles once per appearance,
then use the same drawing code in specimens and desktop cards. User-selected
finishes and increased contrast take precedence over decoration.

## Alternatives

Nine fixed palettes cannot respond to a picture change. A separate theme
loader would duplicate color ownership, wallpaper watching and recovery.

## Consequences

The design can change a card's art and data marks without changing its
provider, controls or saved geometry. The native panel and dock use the
linked COSMIC palette and optional style geometry. Custom widget painting
requires no compositor extensions, continuous animation or wallpaper reads
during rendering.
