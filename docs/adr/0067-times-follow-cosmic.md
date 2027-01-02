# ADR 0067: Times follow COSMIC until a format is chosen here

## Context

Every time Halcyon shows used the 24-hour format unless the person switched it off
under Settings › Clock. COSMIC has the same switch for its own clock. Someone who
reads 2:05 PM in the panel read 14:05 on every widget, and had to find out that
there is a second switch.

The saved setting was a plain yes or no with "yes" as its default. The file could
not say "nobody chose this".

## Decision

**Without a choice in Halcyon, COSMIC decides.** `clock.format_24h` is now yes, no or
nothing. Nothing, whether the key is missing or `null`, means that times follow
"24-hour time" of COSMIC's clock (`military_time` of `com.system76.CosmicAppletTime`).
Where COSMIC has nothing saved either, its own default counts: 12-hour.

**A choice made in Halcyon wins.** The switch under Settings › Clock saves it, and the
line below the switch says who decides at the moment. "Follow COSMIC" gives the
choice back.

**One answer for everyone.** `ClockPreferences::is_24h` is the only place that
decides. The Activity Island, which does not keep the whole configuration, asks
`saved_format_24h`, with the same rule. What COSMIC says is kept beside the setting
while the program runs and is never written to Halcyon's file: a saved copy would
count as a choice.

**A change shows at once.** The widgets, Settings and the Island watch COSMIC's file.
Its folder does not exist before the first change there, so a file watch now also
notices when a missing folder is made.

## Alternatives

- **Read COSMIC once and save the result.** The times would stop following at the
  first start.
- **A second switch, "Use COSMIC's format".** Two switches for one question, and one
  of them has no effect most of the time.
- **Take the format from the system language.** COSMIC lets people choose it apart
  from the language, and the panel beside the widgets shows that choice.
- **Follow the applet's own pattern** (`format_strftime`). It describes one line of
  text with a date, not how a time is written in a calendar or a list.

## Consequences

- Who never chose a format sees the times change to COSMIC's with this version.
- A saved "yes" or "no" stays as it is. Some files hold a "yes" nobody chose, because
  the setup and some looks write all settings at once. They cannot be told apart
  from a choice; "Follow COSMIC" is one click away.
- An older version reads `null` as an unknown value, sets it aside and shows
  24-hour times as before.
- A look or a setup that is shared without a format follows COSMIC on the other
  computer too.
