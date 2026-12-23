# ADR 0042: Widget state follows its widget

## Context

iced keeps each widget's state (focus, press, scroll, open menu) in a tree
beside the widgets, matched again on every frame. COSMIC's iced matches
children by name first. It updated the state it found, but left it at the
child's old index, and wrote the state of a newly added widget over whatever
was there. After a control was added, removed or moved among named siblings,
some widgets were laid out with a neighbor's state, or with none.

At best a control lost its focus or press. When the two had a different number
of children, libcosmic's button indexed past the end and Halcyon stopped:
`index out of bounds: the len is 0 but the index is 0`. A row drops children
without a size, so a spacer that starts to grow was enough. The current
`pop-os/iced` master has the same code.

## Decision

Carry `iced_core` from the pinned revision in `vendor/iced_core` with one
change: rebuild the list of child states in the order of the new widgets. A
named child takes its state along wherever it moves, an unnamed child takes
the state at its position as before, and every other child starts new. Each
widget's state is then always at that widget's index.

`src/widget_state_tests.rs` covers every change between small rows of named
controls. `src/settings/wander_tests.rs` walks through Settings at random.

## Alternatives

- *Avoid conditional children and spacers in Halcyon's views.* Views change
  their children everywhere, and libcosmic's own widgets do too. Nothing would
  catch the next one.
- *Extend `keyed_column`.* It solves this for one list at a time.
- *Push the change to the `profilaz3/iced` branch.* It belongs there, and
  upstream, next. A vendored copy keeps this repository buildable and
  reviewable on its own, like `vendor/iced_winit`.

## Consequences

Updating iced means carrying this change until upstream has it. Every iced
crate must keep resolving to the same `iced_core`, which the two `[patch]`
sections in `Cargo.toml` ensure.
