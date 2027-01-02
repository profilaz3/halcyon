# Choose a look and widgets

Setup opens by itself once, on the very first start of Halcyon. Choose
**Choose a look**. To keep your desktop as it is and go straight to the widget
library, choose **Only add widgets**. You can reopen guided setup from
**Widgets**.

## The three steps

1. **Choose a look.** Pick **My desktop** or a look. A look brings the
   pictured widgets, dock and panel. Tick **Keep my layout** to take only its
   colors and wallpaper; the tick stays while you try other looks. Other
   setups below the gallery include their own starting widgets and leave the
   dock and panel alone.
2. **Your widgets.** Select a tile to add or remove a widget. The checkmark
   shows which ones are selected. The preview uses sample content and
   updates as you edit. **More widgets** opens every other widget, the sets
   and the order. **Dock and panel** opens optional controls.
3. **Review.** Check the preview, startup choice and any optional connections.
   **Change** opens the corresponding editor. **Apply and finish** applies
   the desktop changes together. **Undo setup** restores the previous layout.
   The [usage data preference](PRIVACY.md) takes effect immediately.

**Back** is in the same place on every step and keeps your choices.

Already using Halcyon? Preview a theme on **Looks** and select **Choose widgets**
to continue with that theme and your current layout. If you saved an unfinished
setup, **Resume setup** takes you back to your saved choices.

## Start with a set or pick individual widgets

**More widgets** opens the sets and everything below. Each set replaces the widget selection in the preview. The theme and bars
stay as you chose them. Edit any set by selecting more tiles.

| Set | Starting widgets |
| --- | --- |
| Today | Clock, Weather and Calendar combined in Daily overview |
| Focus | Clock, Focus timer and Notes |
| System | System monitor, Storage and Network |

- Adding or removing a widget of a look creates an editable copy. The
  remaining pictured widgets keep their places when there is room.
- **Clock, weather and calendar in one card** joins the selected parts of
  these three. A weather city is optional and can be added in Review.
- **Order** shows numbered widgets. Drag a row, use its arrows or press
  Alt+Up or Alt+Down. **Reset order** affects only the previewed display.
- **Clear** removes all widgets from the selection. You can finish with an
  empty desktop. **Undo** or Ctrl+Z reverses the last widget edit.
  **Reset** beside the count restores the starting widgets, for a whole look
  those in its picture. You can undo it too.
- **Preview display** changes the monitor you are viewing. **Move selected
  widgets here** changes assignments. If the selection needs more room,
  remove a widget, combine the daily widgets or choose another display.

## Saving, resuming and testing

**Set up later** lets you keep or forget your choices. Home offers **Resume
setup** for choices you kept; setup does not open again by itself (see
[ADR 0068](adr/0068-setup-opens-once.md)). The wizard saves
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
