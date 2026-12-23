# ADR 0047: Split the daily numbers by country

## Context

The public page shows how many computers ran Halcyon each day, and separately which
countries they were first seen in. To see who a busy day came from, or what the numbers
look like without a country, the two have to be combined.

Many countries have a single computer. Its days, published by country, would be
one person's activity from day to day. We say we never publish a record of one
installation.

## Decision

The summary gets `origins`: computers and new computers for each of the last 89 complete
days, and for today, split by country.

- A country is named once at least three computers were seen there in the last 28 days,
  and only the eight largest are.
- Everyone else, including computers with no known country, is **Other countries**. It's
  what is left of the published total, so the parts always add up.
- Our own computers (ADR 0046) are a separate part, **Our own tests**. It doesn't name
  the country, isn't in any other number, and starts switched off on the page.

On the page the countries show their count for the chosen day, and each can be switched off
or on. That changes the daily numbers only.

## Alternatives

- **Name every country.** For 13 of 21 countries it would publish one person's days.
- **Let the switch change every number.** Widgets, systems and problems would have to be
  published for each country, which has the same problem.

## Consequences

- A country can move between its own part and **Other countries** as computers come and go.
- Days older than 89 can't be split, because the reports behind them are deleted.
