# Living themes on the desktop

## Context

Halcyon already derives a shared accent from the wallpaper, follows Day and
Night schedules, and draws card finishes and album lighting. A user may want
a warmer evening surface or a small cue under the pointer while keeping the
chosen accent, wallpaper and widget layout.

## Decision

Two optional widget preferences live under `appearance`. Both default to
off, support Undo and remain local when sharing a look.

- `evening_warmth` warms filled card backgrounds during Night. An active
  Day or Night choice takes precedence over the local evening from 19:00
  to 07:00. The existing desktop wake handles the next boundary for visible
  widgets. Leave text, accents, artwork, transparency and system colors
  alone. Reduce or skip the tint if the effective glass opacity and chosen
  ink require it. Keep contrast assistance and explicit workspace styles
  unchanged.
- `pointer_highlight` draws a short reflection at a card's edge using its
  current accent. Respond to local pointer events and clear on exit.
  Respect reduced motion and contrast assistance. Never track the pointer
  outside the card or request idle frames.

Keep the existing wallpaper color choices in Appearance. Every display uses
the same resolved accent and time of day. The wallpaper analyzer already
selects a connected built-in display first, then a stable connector name.
Manual colors and per-widget choices keep their existing precedence.

## Alternatives

Writing a warmer system theme twice a day would also change application
windows and compete with user edits. Sampling every wallpaper or polling
the global pointer would add background work on an idle desktop.

## Consequences

The effects run in the existing card renderers. They add no independent
timer, network access or wallpaper reads. An explicit workspace style can
temporarily suppress them without changing the saved choices.
