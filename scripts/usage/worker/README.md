# Halcyon reports (Cloudflare Worker + D1)

The activity collector and the public statistics page, live at
<https://halcyon-reports.profilaz3.workers.dev/>.

| Path | What it does |
| --- | --- |
| `POST /v1/report` | Accepts schema 1 to 8 reports (schema 6 adds the feature snapshot, schema 7 the use, problem, setup and system details, schema 8 the Devices widget and page). Same validation, ordering rules and acknowledgements as the former Apps Script collector. Always HTTP 200; `{"ok":false}` on rejection. |
| `GET /v1/report` | Health: `{"service":"halcyon-activity","schema":8}`. |
| `GET /api/summary.json` | Public aggregates, rebuilt hourly, cached for 5 minutes. |
| `GET /` | The dashboard (`public/`), plain HTML, CSS and JS with a strict CSP. |

Halcyon 0.6.1 and later report here. Halcyon 0.2.0 to 0.6.0 still report to
the Google Sheet collector in [`..`](../README.md); those reports are not
forwarded, and the dashboard counts 0.6.1 and later only (`DIRECT_SINCE` in
`src/stats.js`). Changing that value rebuilds every frozen daily total from
retained activity on the next hourly run.

The **Activity journal** opens on the latest UTC day and shows the snapshot
cutoff. Select a date or a chart point to see active, first-time and returning
installations. The comparison line is the median of the seven preceding
completed UTC days. The page refreshes while visible and keeps the last counts
on screen if a refresh fails. It marks a snapshot overdue at two hours old.

Use **Tab** to enter a chart, then the arrow keys to explore its values.
**Home** and **End** jump to the first and last values. **Escape** closes the
tooltip. Each chart also has a labeled table view.

**Release replay** lines up the two latest releases by days since launch.
The date range controls how many days after launch to explore. Each line counts
installations on that exact release out of those reporting a known version for
the selected install method that day. Only completed dates available for both
releases can be compared. The separate time-to-half milestone includes
installations running newer versions and covers all install methods.

## How to read the latest release

The [release card](https://halcyon-reports.profilaz3.workers.dev/#c-latest)
uses two independent sources. There is no way to match a download to an
installation or determine how many individual people downloaded a file.

- **New installations** counts first activity reports in the selected period
  across all versions. A reinstall or enabling sharing later can produce a
  first report. The journal also breaks this out by day, including today.
- **Release adoption** uses the latest report per active installation in the
  selected 7, 30 or 90 days, grouped by its latest install method. The numerator
  requires the exact stable version and excludes reports received before
  publication. An earlier, lower version is evidence of an upgrade. A first
  report on this version counts as first seen here. Other histories stay
  separate. The JSON field is `by_segment[method].windows[days].adoption`.
  The older `latest_share` field keeps its seven-day, version-or-newer semantics.
- **GitHub downloads** counts the latest release's main DEB and Fedora RPMs
  since publication. The usage filters do not apply to these counters. APT
  serves packages separately. DNF can fetch the RPMs from GitHub. The
  `installer_downloads` field is null when counters are unavailable.

### Verification deductions

The Worker only reads public metadata. It uses [GitHub release asset counters](https://docs.github.com/en/rest/releases/assets)
and checks [successful publisher runs](https://github.com/profilaz3/halcyon/actions/workflows/apt-publish.yml)
against the distribution manifest at each run's commit. The
[prepare step](../../apt/live.py) fetches each pinned package once. The
[RPM staging step](../../rpm/distribution.py) fetches each version 3 RPM
again. The Worker checks the published RPM manifest against the pinned digest
before crediting that extra request. Run IDs prevent repeat deductions. Replaced
assets get new IDs and start fresh.

The audited [0.9.0 release](https://github.com/profilaz3/halcyon/releases/tag/v0.9.0)
provides the initial receipts in `src/downloads.js`. Only the successful
attempt of [run 49866608141](https://github.com/profilaz3/halcyon/actions/runs/49866608141)
is included. The first attempt timed out without a per-file log.

| Verified request | Main DEB | Fedora 43 | Fedora 44 |
| --- | ---: | ---: | ---: |
| Published asset hash check | 1 | 1 | 1 |
| Local RPM staging and staged DNF test | 0 | 2 | 2 |
| Successful publisher run | 1 | 2 | 2 |
| Public RPM verification and DNF test | 0 | 2 | 2 |
| Total | 2 | 7 | 7 |

Only add manual receipts backed by release evidence. Do not carry those totals
forward to later versions. **Unclassified** is the remaining request count
after verified deductions, including any unobserved checks, bots and retries.
A release API outage keeps the previous snapshot and timestamp. The Worker
processes up to 30 recent successful runs and four new commits per refresh.
An unavailable proof, gap in run history or counter lag sets
`checks_incomplete`. No schedule-based estimate is subtracted.

## Data

`migrations/0001_initial.sql` defines five tables; `0002_features.sql` adds the schema 6 feature snapshot to `activity` and `0003_details.sql` the schema 7 details:

- `installations`: one row per SHA-256 hashed token: reporting choice, first-use facts, latest activity.
- `activity`: at most one row per installation and UTC day (version, package format, update channel, feature snapshot and schema 7 details as canonical JSON).
- `daily`: anonymous totals per completed day, install method, metric and version, plus per-feature totals. Kept indefinitely.
- `releases`, `meta`: GitHub release dates, public verification receipts, the rollup watermark and the published summary.

Retention matches [PRIVACY.md](../../../docs/PRIVACY.md): activity older than 90
days is deleted, opted-out rows expire 90 days after the status receipt,
enabled rows 90 days after their last activity or choice, and old choice
timestamps are cleared. Turning reporting off deletes that installation's
activity immediately. The hourly cron applies retention, freezes completed days
into `daily`, refreshes release and download metadata and rebuilds the summary.
The first refresh of each UTC day also checks older releases.

Publishing rules (`src/stats.js`): no identifier leaves the database. Every
other count is published exactly, however small: countries, versions, install
methods, settings and weekly cohorts.

Cost: each hourly run reads every retained activity row once. At 1,000 daily
active installations that is about 2 million rows a day, within the free
plan's 5 million. Reports cost 2 to 4 queries each.

## Develop and deploy

```sh
node --test test/*.test.js            # uses node:sqlite, no dependencies
npx wrangler@4.158.0 d1 migrations apply halcyon-reports --remote
npx wrangler@4.158.0 deploy
```

Wrangler reads `CLOUDFLARE_API_KEY` and `CLOUDFLARE_EMAIL` (or an API token)
from the environment. Never log request bodies; Workers observability stays off.

## Importing the former Google Sheet

Export the `Installations` tab as CSV, then:

```sh
node tools/import-sheet.mjs Installations.csv --sql /tmp/import.sql           # dry run, counts only
node tools/import-sheet.mjs Installations.csv --sql /tmp/import.sql --apply
```

The import merges with live data: the higher preference revision wins, an
opt-out wins an equal revision, activity days are combined, and every write is
guarded by the row state that was read, so a report arriving mid-import is
never overwritten. It can be repeated safely. It then clears the rollup
watermark so the next hourly run rebuilds the daily totals for the whole
retained window. Delete the CSV and the generated SQL afterwards.
