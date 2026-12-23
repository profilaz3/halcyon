# Choose a theme and widgets

On first launch, choose **Browse themes**. To keep your current desktop and
go straight to the widget library, choose **Keep my desktop**. You can reopen
guided setup from **Widgets**.

## The three steps

1. **Choose a theme.** Pick **My desktop** or a theme. **Keep my layout**
   keeps the arrangement you already have. **Use full theme** starts with
   the pictured widgets, dock and panel. Other setups below the gallery
   include their own starting widgets.
2. **Your widgets.** Select a tile to add or remove a widget. The checkmark
   shows which ones are selected. The preview uses sample content and
   updates as you edit. **Dock and panel** opens optional controls.
3. **Review.** Check the preview, startup choice and any optional connections.
   **Change** opens the corresponding editor. **Apply and finish** applies
   the desktop changes together. **Undo setup** restores the previous layout.
   The [usage data preference](PRIVACY.md) takes effect immediately.

Already using Halcyon? Preview a theme on **Looks** and select **Choose widgets**
to continue with that theme and your current layout. If you saved an unfinished
setup, **Resume setup** takes you back to your saved choices.

## Start with a set or pick individual widgets

Each set replaces the widget selection in the preview. The theme and bars
stay as you chose them. Edit any set by selecting more tiles.

| Set | Starting widgets |
| --- | --- |
| Today | Clock, Weather and Calendar combined in Daily overview |
| Focus | Clock, Focus timer and Notes |
| System | System monitor, Storage and Network |

- **Theme widgets** tries the arrangement from the picture. Switch it off to
  return to your previous selection. Adding or removing a widget while the
  switch is on creates an editable copy. The remaining pictured widgets
  keep their places when there is room.
- **Combine into a Daily overview** groups the selected parts of Clock,
  Weather and Calendar. A weather city is optional and can be added in Review.
- **Order** shows numbered widgets. Drag a row, use its arrows or press
  Alt+Up or Alt+Down. **Reset order** affects only the previewed display.
- **Clear** removes all widgets from the selection. You can finish with an
  empty desktop. **Undo** or Ctrl+Z reverses the last widget edit.
  **Reset** beside the count restores the starting widgets. You can undo it too.
- **Preview display** changes the monitor you are viewing. **Move selected
  widgets here** changes assignments. If the selection needs more room,
  remove a widget, combine the daily widgets or choose another display.

## Saving, resuming and testing

**Set up later** lets you keep or forget your choices. The wizard saves
its draft in `setup-wizard.json`. The widget draft contains layout choices
and the original layout fields used to detect conflicts. Notes, provider
content, pointer state and local undo history stay out of the widget draft.
Existing saved steps, including `bars`, resume in the corresponding editor.

The [widget planner](../src/settings/wizard/widgets.rs) projects each
display's work area, bar reservations, widget sizes and positions. Preview
and Apply use the same plan. A manual position stays fixed while additions
use free space. See [editable layouts](adr/0040-editable-setup-layouts.md)
for theme positions and [desktop composition](DESKTOP-COMPOSITION.md)
for the rules used by the gallery.

[Native setup tests](../src/settings/wizard_tests.rs) exercise real controls
on a temporary desktop. Check narrow windows with the title bar included,
light and dark mode, reduced motion, hotplug, grouping, keyboard navigation,
restoring an old draft, external changes and Apply followed by Undo.

To run the focused checks from a development checkout, use
`cargo test --locked --bin halcyon -- settings::wizard_tests:: settings::wizard:: settings::view::page_motion::`.
Set `DESKTOP_CARDS_LAYOUT_EVIDENCE` to a directory you own to capture the
native views. The optional `widget_picker_probe` measures construction of
the picker, Order and Review separately from rendering. Test hardware
monitor changes and compositor scaling on a COSMIC desktop as well.
