import test from 'node:test';
import assert from 'node:assert/strict';
import {createD1} from './d1.js';
import {maintain} from '../src/stats.js';
import {activity, computers, crashRow, describeDay, desktop, late, percent, places, problems, staying, tables, today, updates, versions} from '../public/story.js';

const days = ['2026-12-20', '2026-12-21', '2026-12-22'];
const summary = {
  today: '2026-12-23', generated_at: '2026-12-23T10:17:00Z', days,
  latest_release: {version: '0.9.5', date: days[1]},
  releases: [{version: '0.9.5', date: days[1], days_to_half: 1, baseline: false}, {version: '0.6.1', date: '2026-11-05', days_to_half: null, baseline: true}],
  installer_downloads: {version: '0.9.5', total: 33, checks: 15, unclassified: 18, assets: []},
  origins: [{key: 'BR', name: 'Brazil', active: [4, 4, 6], new: [0, 1, 0], today: 2}, {key: 'other', name: 'Other countries', active: [10, 10, 12], new: [0, 1, 1], today: 5},
    {key: 'ours', name: 'Our own tests', active: [1, 1, 3], new: [1, 0, 0], today: 1}],
  by_segment: {all: {
    active: [14, 14, 18], new: [0, 2, 1], today: 7, windows: {7: {active: 23, adoption: {current: 11}}},
    versions: {names: ['0.9.5', '0.9.0', '0.8.5', '0.8.0', '0.7.8', 'Not reported'],
      counts: {'0.9.5': [0, 3, 10], '0.9.0': [10, 9, 4], '0.8.5': [2, 1, 1], '0.8.0': [1, 1, 1], '0.7.8': [1, 0, 1], 'Not reported': [0, 0, 1]}},
    countries: [{key: 'PT', name: 'Portugal', count: 3}, {key: 'EG', name: 'Egypt', count: 1}, {key: 'IN', name: 'India', count: 1}, {key: 'unknown', name: 'Not reported', count: 5}],
    install_methods: [{key: 'deb', name: 'DEB package', count: 3}, {key: 'unknown', name: 'Not reported', count: 1}], frequency: [],
  }},
  cohorts: [{start: '2026-11-09', size: 7, rates: [1, 4 / 7, 4 / 7, 3 / 7, 3 / 7]}, {start: '2026-11-16', size: 3, rates: [1, 2 / 3, 2 / 3, 2 / 3, 1 / 3]}, {start: '2026-12-14', size: 10, rates: [1]}],
  features: {widgets: {known: 4, items: [{name: 'Clock', on: 2}, {name: 'Music', on: 3}, {name: 'Focus', on: 0}]},
    switches: [{name: 'Islands', known: 5, on: 1}, {name: 'Penumbra', known: 5, on: 0}],
    theme_style: [{key: 'soft', name: 'Soft', count: 1}, {key: 'unknown', name: 'Not reported', count: 9}], wallpaper_effect: []},
  details: {reported: 4, problems: {clean: 3, items: [{name: 'Internal error', installations: 1, count: 7}]},
    system: {reported: 4, distro: [{key: 'pop 24.04', name: 'Pop!_OS 24.04', count: 2}, {key: 'pop 26.04', name: 'Pop!_OS 26.04', count: 1}, {key: 'arch', name: 'Arch Linux', count: 1}], cosmic: [], gpu: [{key: 'amd', name: 'AMD', count: 4}, {key: 'intel', name: 'Intel', count: 2}]}},
};

const now = new Date('2026-12-23T10:30:00Z');

test('a day reads as a sentence, and only the day before today is yesterday', () => {
  const [first, second, third] = activity(summary);
  assert.deepEqual(describeDay(third, now), {line: 'computers ran Halcyon yesterday', detail: 'Tuesday 22 December · 4 more than the day before · 1 new computer'});
  assert.deepEqual(describeDay(second, now), {line: 'computers ran Halcyon on Monday 21 December', detail: 'The same as the day before · 2 new computers · 0.9.5 came out'});
  assert.equal(describeDay(first, now).detail, '', 'nothing is known about the day before the first');
  assert.equal(describeDay({...first, active: 1}, now).line, 'computer ran Halcyon on Sunday 20 December');
});

test('today is shown only while the numbers are from today', () => {
  assert.equal(today(summary, undefined, now), 7);
  const midnight = new Date('2026-12-24T00:05:00Z');
  assert.equal(today(summary, undefined, midnight), null, 'yesterday is not passed off as today before the first update');
  assert.equal(describeDay(activity(summary)[2], midnight).line, 'computers ran Halcyon on Tuesday 22 December');
});

test('switching a country off or our tests on changes the daily numbers', () => {
  const view = off => [...activity(summary, off).map(d => d.active), today(summary, off, now)];
  assert.deepEqual(view(), [14, 14, 18, 7], 'our own tests start switched off');
  assert.deepEqual(view(['ours', 'BR']), [10, 10, 12, 5]);
  assert.deepEqual(view([]), [15, 15, 21, 8]);
  assert.deepEqual(view(['BR', 'other', 'ours']), [0, 0, 0, 0]);
  assert.deepEqual(activity(summary, ['BR'])[2].origins, [6, 12, 3], 'a day shows every part, also those switched off');
  assert.equal(describeDay(activity(summary, ['ours', 'BR'])[2], now).detail, 'Tuesday 22 December · 2 more than the day before · 1 new computer');
});

test('headings follow the numbers', () => {
  assert.equal(desktop(summary).title, 'Music and Clock are on the most desktops.');
  assert.deepEqual(desktop(summary).styles.map(s => [s.name, s.share]), [['Soft', 1]], 'unreported styles are left out');
  assert.deepEqual(desktop(summary).extras.map(s => s.name), ['Islands'], 'nothing is listed that nobody uses');
  assert.equal(updates(summary).title, 'Half of everyone was on Halcyon 0.9.5 within a day.');
  assert.match(updates(summary).downloads, /18 times, not counting 15 tests of our own/);
  const early = structuredClone(summary);
  early.releases[0].days_to_half = null; early.installer_downloads = null;
  assert.equal(updates(early).title, 'Halcyon 0.9.5 is out, and 48% already run it.');
  assert.equal(updates(early).downloads, '');
  assert.equal(computers(summary).title, '75% run Pop!_OS.');
  assert.equal(problems(summary).title, '3 of 4 computers had no problems in four weeks.');
  assert.equal(percent(.004), '<1%');
});

test('people who stay are counted only in groups old enough to know', () => {
  const {points, title} = staying(summary);
  assert.deepEqual(points.map(p => [p.stayed, p.of]), [[20, 20], [6, 10], [6, 10], [5, 10], [4, 10]]);
  assert.equal(title, '40% are still here four weeks later.');
});

test('places name the countries with one computer and leave out unknown ones', () => {
  assert.deepEqual(places(summary), {title: 'Halcyon runs in 3 countries.', top: [{name: 'Portugal', count: 3, of: 5, share: .6}], one: ['Egypt', 'India']});
});

test('version shares add up to everyone each day', () => {
  const {series} = versions(summary);
  assert.deepEqual(series.map(s => s.name), ['0.9.5', '0.9.0', '0.8.5', '0.8.0', 'Older']);
  assert.deepEqual(series.at(-1).values, [1, 0, 2]);
  for (const i of [0, 1, 2]) assert.ok(Math.abs(series.reduce((n, s) => n + s.shares[i], 0) - 1) < 1e-9);
});

test('a summary is late after two hours, on any clock', () => {
  assert.equal(late(summary, new Date('2026-12-23T13:16:00+01:00')), false);
  assert.equal(late(summary, new Date('2026-12-23T13:17:00+01:00')), true);
});

test('crash reports are listed by where they happened', () => {
  assert.deepEqual(crashRow({place: null, part: 'activity', version: '0.9.6', reports: 1200}), ['Not known', 'Activity Island', '0.9.6', '1,200']);
});

test('a collector without a single report still makes a page', async () => {
  const empty = await maintain(createD1(), new Date('2026-12-23T10:17:00Z'), {fetchImpl: async () => new Response('[]')});
  assert.deepEqual(activity(empty), []);
  for (const part of [desktop, updates, staying, places, computers, problems]) assert.equal(part(empty), null);
  assert.deepEqual(versions(empty).series, []);
  for (const t of [...tables(empty), ...tables(summary)]) for (const row of t.rows) assert.equal(row.length, t.head.length, t.name);
  assert.ok(tables(summary).some(t => t.name === 'Weekly groups'));
});
