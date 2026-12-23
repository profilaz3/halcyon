# The open island is the day at a glance

## Context

With nothing in front, the open Activity Island showed its choices as small
pills of different widths, centred under a left-aligned hint. Names came and
went with the room left over: Settings could be a bare gear in one setup and
a word in the next, and Bluetooth and Recent never had a name. The card also
said nothing: it was a menu.

Other islands agree on two things. Apple's guidance for the expanded Dynamic
Island asks for content that reaches even margins, and for a glance before a
control. NotchNook opens on the calendar with its actions beside it.

## Decision

- The quick actions are one row of round buttons, close together at the end
  of the card, each with a glyph in its own colour. One that is on is filled
  with that colour. Their names are in tooltips below them, clear of the
  title line's buttons.
- With an event on now or still to come today, the card opens on it: its
  title, how soon it is and its times, beside a mark in its calendar's
  colour. It leads to the event's card. The title line has the day and its
  weather.
- Without one, nothing is said about it. The day's name, its date and its
  weather take the place, and the buttons stay where they are. No calendar,
  a free day, the end of the last event, a dismissed event and a calendar
  that could not be refreshed all count as none.
- Focus is one of the buttons. It was a row that only a click revealed.
- Settings is a button on the title line, beside All activities.
- Recent and Devices give way when the day would lose its weather or the
  event its times. All activities lists both.
- The daemon sends one more key, `weather`: the current reading as text, in
  the person's own unit. It is sent only while the reading is current, since
  the card has no room to say that it is old. Nothing is fetched for it.
- The next event is today's before tomorrow's, even once it has begun.

## Alternatives

- One row of equal tiles, with or without an event. It was built first and
  is tidy, but still a menu.
- On a day without events, the buttons alone across the card with their names
  under them. Built second: they end up far apart, and move whenever an event
  comes or goes.
- One slim line of glyphs. It is the smallest, and its names are only in
  tooltips.
- Rows that each hold their control, such as timer lengths. The card gets
  taller than any activity it stands in for.
- A line such as "Nothing today" in place of the event. It takes the room to
  say that there is nothing to see.
- Sending the temperature and code and wording them in the applet. The unit
  and the words are the daemon's; two copies could disagree.

## Consequences

The card is no taller than before and other cards keep their buttons. The
applet accepts a snapshot without `weather`, so an applet and a daemon from
the two sides of an update still talk. The other way round the older applet
refuses the key until it restarts into the update, which it does by itself.
A new quick action is one entry in `quick_actions.rs`, and needs a name that
is clear from its glyph.
