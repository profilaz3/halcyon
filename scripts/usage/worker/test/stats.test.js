import test from 'node:test';
import assert from 'node:assert/strict';
import {createD1} from './d1.js';
import worker, {handleReport} from '../src/index.js';
import {dayOf, isoDay} from '../src/report.js';
import {DIRECT_SINCE, buildSummary, compareVersions, maintain, rollupDay} from '../src/stats.js';

const start = new Date('2026-10-26T09:00:00Z'); // a Monday
const at = days => new Date(+start + days * 86400000);
const tokenOf = i => i.toString(16).padStart(64, '0');
const report = (i, extra = {}) => ({schema: 5, kind: 'activity', installation: tokenOf(i), revision: 0, version: '0.5.6',
  country: i % 3 ? 'HR' : 'DE', first_started_at: null, package_format: 'deb', update_channel: 'apt',
  installed_app_version: '0.5.6', ...extra});
const post = (env, body, now) => handleReport(new Request('https://reports.test/v1/report', {method: 'POST', body: JSON.stringify(body)}), env, now);
const releases = async () => new Response(JSON.stringify([
  {tag_name: 'v0.6.0', published_at: at(7).toISOString(), draft: false, prerelease: false},
  {tag_name: 'v0.5.6', published_at: '2026-10-20T10:00:00Z', draft: false, prerelease: false},
  {tag_name: 'v0.7.0-rc1', published_at: at(8).toISOString(), draft: false, prerelease: true},
]));

test('the partial UTC day becomes history only after midnight, including new and per-method counts', async () => {
  const env = {DB: createD1()};
  const before = new Date('2026-11-18T23:59:00Z'), after = new Date('2026-11-19T00:01:00Z');
  const direct = i => report(i, {version: '0.6.1', installed_app_version: '0.6.1',
    package_format: i === 2 ? 'rpm' : 'deb', update_channel: i === 2 ? 'dnf' : 'apt'});
  await post(env, direct(1), new Date(+before - 86400000));
  for (const i of [1, 1, 2]) await post(env, direct(i), before);
  const partial = await maintain(env.DB, before, {fetchImpl: releases});
  assert.equal(partial.days.at(-1), '2026-11-17');
  assert.equal(partial.by_segment.all.today, 2);
  assert.equal(partial.by_segment.all.today_new, 1);
  assert.equal(partial.by_segment.deb.today_new, 0);
  assert.equal(partial.by_segment.rpm.today_new, 1);
  const next = await maintain(env.DB, after, {fetchImpl: releases});
  assert.equal(next.days.at(-1), '2026-11-18');
  assert.equal(next.by_segment.all.yesterday, 2);
  assert.equal(next.by_segment.all.new.at(-1), 1);
  assert.equal(next.by_segment.all.today, 0);
  assert.equal(next.by_segment.all.today_new, 0);
});

test('versions sort numerically with pre-releases first', () => {
  assert.deepEqual(['0.10.0', '0.9.1', '0.9.1-rc1', '0.2.0'].sort(compareVersions), ['0.2.0', '0.9.1-rc1', '0.9.1', '0.10.0']);
});

test('a day rolls up per install method and version', () => {
  const rows = [
    {n: 1, day: 5, version: '0.6.0', format: 'deb', channel: 'apt', first: 5, country: 'HR'},
    {n: 2, day: 5, version: '0.5.6', format: 'rpm', channel: 'dnf', first: 1, country: 'HR'},
    {n: 3, day: 5, version: null, format: 'unknown', channel: 'unknown', first: null, country: null},
    {n: 1, day: 6, version: '0.6.0', format: 'deb', channel: 'apt', first: 5, country: 'HR'},
  ];
  const out = rollupDay(rows, 5);
  const get = (segment, metric, key = '') => out.find(r => r.segment === segment && r.metric === metric && r.key === key)?.value;
  assert.equal(get('all', 'active'), 3);
  assert.equal(get('all', 'new'), 1);
  assert.equal(get('deb', 'active'), 1);
  assert.equal(get('all', 'version', 'unknown'), 1);
  assert.equal(get('source', 'active'), undefined);
});

test('end to end: hourly maintenance publishes exact aggregates only', async () => {
  const env = {DB: createD1()};
  // 12 deb installations every day for 21 days; 3 rpm ones.
  // From day 8 (after 0.6.0 is published on day 7) installations move to 0.6.0.
  for (let d = 0; d < 21; d++) {
    for (let i = 1; i <= 12; i++) {
      if (i > 6 && d % 2) continue;
      await post(env, report(i, d >= 8 && i <= 8 ? {version: '0.6.0', installed_app_version: '0.6.0'} : {}), at(d));
    }
    for (let i = 13; i <= 15; i++) await post(env, report(i, {package_format: 'rpm', update_channel: 'manual', country: 'BR'}), at(d));
  }
  await post(env, report(99, {country: 'JP'}), at(14)); // a lone country and a late cohort member
  await post(env, {schema: 3, kind: 'status', installation: tokenOf(200), revision: 1, enabled: false, changed_at: 1}, at(3));

  const summary = await maintain(env.DB, at(21), {fetchImpl: releases, since: '0.5.6'});
  const text = JSON.stringify(summary);
  assert.equal(/[0-9a-f]{64}/.test(text), false, 'no installation hashes in the public summary');
  assert.equal(summary.history_start, '2026-10-26');
  assert.equal(summary.days.length, 21);
  assert.deepEqual(summary.segments.map(s => s.id), ['all', 'deb', 'rpm'], 'every install method seen gets a filter');

  const all = summary.by_segment.all;
  assert.equal(all.active[0], 15);
  assert.equal(all.active[1], 9);
  assert.equal(all.new[0], 15);
  assert.equal(all.windows[7].active, 15);
  assert.equal(all.windows[7].complete, true);
  assert.equal(all.windows[30].complete, false);
  assert.equal(all.windows[7].previous, 16);
  assert.deepEqual(all.versions.names, ['0.6.0', '0.5.6']);
  assert.deepEqual(all.install_methods.map(m => [m.name, m.count]), [['DEB package', 13], ['RPM package', 3]]);
  assert.deepEqual(all.countries.map(c => [c.name, c.count]), [['Croatia', 8], ['Germany', 4], ['Brazil', 3], ['Japan', 1]],
    'small groups are shown with their exact count');
  assert.ok(all.updates.total >= 13 && all.updates.on === 13);
  assert.equal(all.frequency.reduce((n, b) => n + b.count, 0), all.installs_28d);

  assert.equal(summary.latest_release.version, '0.6.0');
  const r060 = summary.releases.find(r => r.version === '0.6.0');
  assert.equal(r060.days_to_half, 1);
  assert.equal(summary.releases.some(r => r.version === '0.5.6'), false, 'released before history starts');
  assert.equal(summary.releases.some(r => r.version.includes('rc')), false);

  assert.equal(summary.cohorts[0].start, '2026-10-26');
  assert.equal(summary.cohorts[0].size, 15);
  assert.equal(summary.cohorts[0].rates[0], 1);
  assert.equal(summary.cohorts.find(c => c.start === '2026-11-09').size, 1, 'a cohort of one is shown');
  assert.equal(summary.opt_out_share, 1 / 17);
  assert.deepEqual(summary.sharing, {on: 16, off: 1});

  const response = await worker.fetch(new Request('https://reports.test/api/summary.json'), env);
  assert.equal(response.status, 200);
  assert.equal(response.headers.get('Cache-Control'), 'no-cache', 'an old copy may not fit a newer page');
  assert.equal((await response.json()).generated_at, summary.generated_at);

  // Completed days are frozen: a later opt-out does not rewrite yesterday.
  const before = env.DB.raw.prepare(`SELECT value FROM daily WHERE day = ? AND segment = 'all' AND metric = 'active'`).get(dayOf(at(20))).value;
  await post(env, {schema: 3, kind: 'status', installation: tokenOf(1), revision: 1, enabled: false, changed_at: 2}, at(21));
  const again = await maintain(env.DB, new Date(+at(21) + 3600000), {fetchImpl: releases, since: '0.5.6'});
  assert.equal(again.by_segment.all.active[20], before);
});

test('only direct reports count: older versions and days before the release are left out', async () => {
  assert.equal(DIRECT_SINCE, '0.6.1');
  const env = {DB: createD1()};
  const direct = async () => new Response(JSON.stringify([
    {tag_name: 'v0.6.1', published_at: at(5).toISOString(), draft: false, prerelease: false},
    {tag_name: 'v0.6.0', published_at: at(5).toISOString(), draft: false, prerelease: false},
  ]));
  for (let d = 0; d < 10; d++) {
    // Eight installations on 0.6.0 throughout; six move to 0.6.1 on release day.
    for (let i = 1; i <= 8; i++) await post(env, report(i, {version: '0.6.0'}), at(d));
    // A pre-release 0.6.1 build tested before the release does not start history.
    if (d === 2) await post(env, report(50, {version: '0.6.1'}), at(d));
    if (d >= 5) for (let i = 11; i <= 16; i++) await post(env, report(i, {version: '0.6.1'}), at(d));
  }
  await post(env, {schema: 3, kind: 'status', installation: tokenOf(3), revision: 1, enabled: false, changed_at: 1}, at(9));
  // An earlier run under the old scope froze days that counted 0.6.0.
  await maintain(env.DB, at(8), {fetchImpl: direct, since: '0.6.0'});
  const summary = await maintain(env.DB, at(10), {fetchImpl: direct});
  assert.equal(summary.since_version, '0.6.1');
  assert.equal(summary.history_start, isoDay(dayOf(at(5))));
  assert.deepEqual(summary.by_segment.all.active, [6, 6, 6, 6, 6]);
  assert.deepEqual(summary.by_segment.all.versions.names, ['0.6.1']);
  // Everything counted runs 0.6.1 or newer, so 0.6.1 is the baseline: no
  // adoption time, no latest-version share, and 0.6.0 is not a release here.
  assert.deepEqual(summary.releases, [{version: '0.6.1', date: isoDay(dayOf(at(5))), days_to_half: null, baseline: true}]);
  assert.equal(summary.by_segment.all.latest_share, null);
  assert.equal(summary.by_segment.all.windows[7].active, 6);
  assert.equal(summary.opt_out_share, 0, 'an older version turning sharing off is not counted');
  const days = env.DB.raw.prepare(`SELECT MIN(day) AS first FROM daily`).get().first;
  assert.equal(days, dayOf(at(5)), 'totals frozen under the old scope are rebuilt');
});

test('summary handles an empty database', () => {
  const summary = buildSummary({rows: [], daily: [], releases: [], statuses: [], now: start});
  assert.equal(summary.history_start, null);
  assert.deepEqual(summary.days, []);
  assert.equal(summary.by_segment.all.windows[7].active, 0);
  assert.equal(summary.retention_4w, null);
  assert.equal(summary.opt_out_share, null);
  assert.equal(isoDay(dayOf(start)), summary.today);
});

test('summary endpoint is not ready before the first maintenance run', async () => {
  const response = await worker.fetch(new Request('https://reports.test/api/summary.json'), {DB: createD1()});
  assert.equal(response.status, 503);
});

test('adoption counts each latest report once, separates first reports and upgrades, and includes today', async () => {
  const env = {DB: createD1()};
  const version = '0.9.0', old = '0.8.5';
  const fetchImpl = async () => Response.json([{tag_name: 'v' + version, published_at: at(10).toISOString()}]);
  const send = (i, v, when, rpm = false) => post(env, report(i, {version: v,
    package_format: rpm ? 'rpm' : 'deb', update_channel: rpm ? 'dnf' : 'apt'}), when);
  await send(1, old, at(1));
  await send(1, version, at(10), true); // Upgraded and changed install method.
  await send(1, version, at(11), true);
  await send(2, version, at(10));
  await send(2, version, at(11));
  await send(3, version, at(10));
  await send(3, old, at(11)); // Rolled back.
  await send(4, '0.10.0-dev', at(11)); // Newer build is not the release.
  await send(5, old, at(11));
  await send(5, version, new Date(+at(11) + 1)); // Replaces same-day row.
  await send(6, version, new Date(+at(10) - 1000)); // Before publication.
  await send(7, version, at(11)); // First report today.
  const summary = await maintain(env.DB, new Date(+at(11) + 2000), {fetchImpl});
  const {all, deb, rpm} = summary.by_segment;
  assert.equal(all.windows[7].active, 7);
  assert.equal(all.windows[7].new, 6);
  assert.equal(all.today_new, 3);
  assert.deepEqual(all.windows[7].adoption, {current: 4, first_seen: 2, upgraded: 2, other: 0});
  assert.deepEqual(rpm.windows[30].adoption, {current: 1, first_seen: 0, upgraded: 1, other: 0});
  assert.deepEqual(deb.windows[7].adoption, {current: 3, first_seen: 2, upgraded: 1, other: 0});
  assert.doesNotMatch(JSON.stringify(summary), /received_at|firstVersion|first_version|[0-9a-f]{64}/);
  const later = await maintain(env.DB, at(18), {fetchImpl});
  assert.equal(later.by_segment.all.windows[7].adoption.current, 0);
  assert.equal(later.by_segment.all.windows[30].adoption.current, 4);
  await post(env, {schema: 3, kind: 'status', installation: tokenOf(1), revision: 1, enabled: false, changed_at: 1}, at(18));
  const optedOut = await maintain(env.DB, at(18), {fetchImpl});
  assert.equal(optedOut.by_segment.all.windows[30].adoption.upgraded, 1);
});

test('missing history and a missing release are distinct from confirmed upgrades', () => {
  const now = at(12), day = dayOf(now);
  const rows = [{n: 1, version: '0.9.0', day, first: day - 100, firstVersion: null, format: 'deb'}];
  const summary = releases => buildSummary({rows, daily: [], statuses: [], releases, now}).by_segment.all.windows[7];
  assert.equal(summary([]).adoption, null);
  assert.deepEqual(summary([{version: '0.9.0', published_day: day - 1}]).adoption,
    {current: 1, upgraded: 0, first_seen: 0, other: 1});
});

test('our own computers are left out, also of days already counted, and can come back', async () => {
  const env = {DB: createD1()}, first = new Date('2026-11-18T12:00:00Z'), next = new Date('2026-11-19T12:00:00Z');
  const direct = i => report(i, {version: '0.6.1', installed_app_version: '0.6.1'});
  for (const i of [1, 2]) for (const day of [first, next]) await post(env, direct(i), day);
  const {results} = await env.DB.prepare('SELECT id FROM installations ORDER BY id').all();
  const counts = s => [s.by_segment.all.active.at(-1), s.by_segment.all.today, s.by_segment.all.installs_28d, s.sharing.on];
  assert.deepEqual(counts(await maintain(env.DB, next, {fetchImpl: releases})), [2, 2, 2, 2]);
  await env.DB.prepare(`INSERT INTO own (id, note) VALUES (?, 'ours')`).bind(results[0].id).run();
  assert.deepEqual(counts(await maintain(env.DB, next, {fetchImpl: releases})), [1, 1, 1, 1]);
  await post(env, direct(1), new Date('2026-11-19T13:00:00Z'));
  assert.deepEqual(counts(await maintain(env.DB, next, {fetchImpl: releases})), [1, 1, 1, 1], 'later runs keep it out');
  await env.DB.prepare('DELETE FROM own').run();
  assert.deepEqual(counts(await maintain(env.DB, next, {fetchImpl: releases})), [2, 2, 2, 2]);
});

test('our own country is left out, while computers with no known country still count', async () => {
  const env = {DB: createD1()}, now = new Date('2026-11-19T12:00:00Z');
  const direct = (i, country) => report(i, {version: '0.6.1', installed_app_version: '0.6.1', country});
  for (const [i, country] of [[1, 'HR'], [2, 'HR'], [3, 'DE'], [4, null]]) await post(env, direct(i, country), now);
  const counts = async () => { const s = await maintain(env.DB, now, {fetchImpl: releases}); return [s.by_segment.all.today, s.sharing.on]; };
  assert.deepEqual(await counts(), [4, 4]);
  await env.DB.prepare(`INSERT INTO meta (key, value) VALUES ('own_country', 'HR')`).run();
  assert.deepEqual(await counts(), [2, 2]);
});

test('days are split by country, but a country with fewer than three computers is not named', async () => {
  const env = {DB: createD1()}, first = new Date('2026-11-18T12:00:00Z'), next = new Date('2026-11-19T12:00:00Z');
  const direct = (i, country) => report(i, {version: '0.6.1', installed_app_version: '0.6.1', country});
  await env.DB.prepare(`INSERT INTO meta (key, value) VALUES ('own_country', 'HR')`).run();
  const people = [[1, 'BR'], [2, 'BR'], [3, 'BR'], [4, 'EG'], [5, 'EG'], [6, null], [7, 'HR']];
  for (const [i, country] of people) await post(env, direct(i, country), first);
  for (const [i, country] of [people[0], people[3], people[6]]) await post(env, direct(i, country), next);
  const s = await maintain(env.DB, next, {fetchImpl: releases});
  assert.deepEqual(s.origins, [
    {key: 'BR', name: 'Brazil', active: [3], new: [3], today: 1},
    {key: 'other', name: 'Other countries', active: [3], new: [3], today: 1},
    {key: 'ours', name: 'Our own tests', active: [1], new: [1], today: 1},
  ]);
  assert.equal(s.by_segment.all.active.at(-1), 6, 'ours are only in their own part');
  assert.ok(!JSON.stringify(s.origins).includes('Egypt') && !JSON.stringify(s).includes('Croatia'));
});
