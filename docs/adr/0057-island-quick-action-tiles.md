# The open island's quick actions are equal tiles

## Context

With nothing in front, the open Activity Island showed its choices as small
pills of different widths, centred under a left-aligned hint. Names came and
went with the room left over: Settings could be a bare gear in one setup and
a word in the next, and Bluetooth and Recent never had a name.

Other islands agree on the opposite. Apple's guidance for the expanded
Dynamic Island asks for even margins between rounded shapes and the edge, and
content that reaches it. Ambxst and NotchNook use one row of same-sized
controls, fill the active one with colour, and keep settings out of the row.

## Decision

- One row of equal tiles from margin to margin: a glyph in its own colour
  above its name. Do Not Disturb takes the width its name needs and the
  others share the rest, so no name is shortened or dropped.
- A tile that is on is filled with its colour. The moon beside the title is
  left out while the tile shows the same thing.
- Settings is a button on the title line, beside All activities.
- The hint about dragging files moves to the Shelf tile's tooltip. The other
  tiles say what they are, so they have none; it would cover the title line.
- Only where a full row of five cannot hold its names, on a display about
  400 logical pixels wide, does every tile show its glyph alone. The name
  stays in its tooltip and for assistive technology.

## Alternatives

- Round buttons with captions, as in the music and timer cards. The targets
  are smaller and the row still floats inside the card.
- Settings as one more tile. It is not something to switch during the day,
  and six tiles leave no room for names on a laptop.

## Consequences

The card is no taller than before and other cards keep their buttons. A new
quick action is one entry in `quick_actions.rs`; a sixth tile would need
shorter names or a second row.
