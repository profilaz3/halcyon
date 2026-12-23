# Five menu entries, and Settings on one page

## Context

The menu had Looks, Widgets, Appearance, Desktop, App settings and Changes.
Three of them opened lists of links, and most opened a second list inside the
menu. Dock and panel and Wallpaper, which people look for first, were a level
down. The same page could be reached as a menu item, a card and a link, so it
was hard to say where anything lived.

## Decision

The menu has five entries: Looks, Widgets, Dock and panel, Wallpaper and
Settings. An entry opens its page and nothing unfolds inside the menu: each
page shows or links to everything that belongs to it.

- Looks: Appearance with Themes, Materials and Colors & typography, saved
  looks, Time of day.
- Widgets: every widget's page.
- Dock and panel: the dock's and the panel's options, Activity Island, Edge
  menu.
- Wallpaper: Weather effects, Desktop icons.
- Settings: startup, updates, interface, privacy, help, Windows, Shortcuts,
  Accessibility and Changes.

Settings is one page of three short cards, "Halcyon", "Desktop" and "Go back",
that fits a small window. Starting at sign-in and the background service are
switched on it, so "Running and startup" is no longer a page. "Go back" has
Changes, the desktop from before Halcyon, setup and "Stop using Halcyon". A row
that opens a page shows the current choice. What an update brought is named
beside the page's title, so it takes no room from the cards.

The Desktop page is gone, as it only held links. Appearance keeps its page and
key. Changes keeps its page and key, and loses its place at the bottom of the
menu; what waits for a decision is still listed in the menu, and marked on
Settings.

## Alternatives

Keeping the unfolding lists for quick jumps between widgets. Widgets shows all
of them at once, so the list repeated it and pushed the other entries away.

Handing Windows, Shortcuts and Accessibility to COSMIC Settings, as the mockup
did. Halcyon has choices COSMIC does not offer; they stay until those are
compared one by one.

## Consequences

Going from one widget to another takes Back and a click, or a search. The key
`desktop-controls` no longer opens a page.
