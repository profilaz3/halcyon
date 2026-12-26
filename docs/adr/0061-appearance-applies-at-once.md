# Appearance applies at once

- Status: Accepted
- Amends: [0032 Visual editing in Look studio](0032-visual-look-editor.md)
- Follows: [0003 Settings as direct actions](0003-settings-interactions-and-state.md)

## Context

Appearance opened the visual editor. The first edit there quietly started a
look of its own: the page showed "Not applied", a list of tabs and a review at
the bottom, while the desktop did not change. Every other settings page applies
a choice right away. A person who only wanted other corners had to find out what
the unapplied thing was, and scroll to finish it.

## Decision

Appearance is a plain settings page. A picture of the desktop is on the left.
On the right is one row for each thing that changes every widget: accent, cards,
background, see-through, tint, corners, outline, shadow and **Easier to read**.
Each applies at once and can be undone. A row that the style in use would ignore
is left out. The page fits the default window without scrolling.

The visual editor keeps its preview and review, and opens from **Themes**, where
making a look is the purpose.

`/appearance/widget_shadow` is now also written directly. Its values and default
are the ones from 0032.

A draft of the old kind (`Appearance` in the saved unfinished work) opens as an
unfinished look, so nobody loses one with the update.

## Alternatives

- *Keep the draft and move the review to the top.* It still asks people to
  apply a change that every other page has already made.
- *Apply each edit of the visual editor.* The editor can change the wallpaper,
  bars and single widgets together. Those need the one review they have.

## Consequences

- Several tries leave several entries in Changes. Undo takes them back in order.
- Appearance no longer edits the wallpaper or one widget's glass. Wallpaper and
  each widget's page already do.
