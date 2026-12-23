import test from 'node:test';
import assert from 'node:assert/strict';
import {createD1} from './d1.js';
import worker, {handleCrash} from '../src/index.js';
import {MAX_NEW_ROWS_PER_DAY, validPlace, validateCrash} from '../src/crash.js';
import {applyRetention} from '../src/report.js';
import {maintain} from '../src/stats.js';

const now = new Date('2026-12-23T12:00:00Z');
const later = days => new Date(+now + days * 86400000);
const crash = {schema: 1, kind: 'crash', version: '0.9.6', part: 'settings', place: 'src/settings/view/pages.rs:210',
  times: 2, package_format: 'deb', distro: 'pop', distro_version: '24.04', cosmic: '1.12.0', gpu: ['nvidia', 'amd']};
const post = (env, body, at = now) => handleCrash(new Request('https://reports.test/v1/crash', {
  method: 'POST', body: typeof body === 'string' ? body : JSON.stringify(body)}), env, at).then(r => r.json());
const rows = db => db.raw.prepare('SELECT * FROM crashes ORDER BY day, place').all().map(r => ({...r}));

test('accepts only a crash report and nothing beside it', () => {
  assert.equal(validateCrash(JSON.stringify(crash)).part, 'settings');
  assert.ok(validateCrash(JSON.stringify({...crash, place: null, distro: null, distro_version: null, cosmic: null, gpu: null})));
  for (const bad of [{...crash, message: 'secret'}, {...crash, installation: 'a'.repeat(64)}, {...crash, part: 'panel'},
    {...crash, times: 0}, {...crash, times: 1.5}, {...crash, gpu: []}, {...crash, version: 'x'}, {...crash, schema: 2}, null, []])
    assert.throws(() => validateCrash(JSON.stringify(bad)), JSON.stringify(bad));
  assert.throws(() => validateCrash(' '.repeat(4097)));
});

test('a place is a source file and line, never a path on someone’s computer', () => {
  for (const good of ['src/main.rs:1', 'library/core/src/option.rs:2100', 'zbus-5.17.0/src/connection/mod.rs:99', 'vendor/iced_winit/src/lib.rs:7'])
    assert.ok(validPlace(good), good);
  for (const bad of ['/home/ana/src/main.rs:1', 'main.rs:1', 'src/../x.rs:1', 'src/main.rs', 'src/main.rs:0', 'src/a b.rs:1',
    'src/<b>.rs:1', `src/${'a'.repeat(130)}.rs:1`]) assert.ok(!validPlace(bad), bad);
});

test('reports add up without saying who sent them', async () => {
  const db = createD1(), env = {DB: db};
  assert.deepEqual(await post(env, crash), {ok: true});
  assert.deepEqual(await post(env, {...crash, times: 1}), {ok: true});
  assert.deepEqual(await post(env, {...crash, extra: 1}), {ok: false});
  assert.deepEqual(rows(db), [{day: 20810, version: '0.9.6', part: 'settings', place: 'src/settings/view/pages.rs:210',
    package_format: 'deb', distro: 'pop 24.04', cosmic: '1.12.0', gpu: 'amd+nvidia', reports: 2, times: 3}]);
  const summary = await maintain(db, now, {fetchImpl: async () => new Response('[]')});
  assert.deepEqual(summary.crashes, [{version: '0.9.6', part: 'settings', place: 'src/settings/view/pages.rs:210', reports: 2, times: 3, last: '2026-12-23'}]);
});

test('a flood of made-up places is bounded and known crashes still count', async () => {
  const db = createD1(), env = {DB: db};
  await post(env, crash);
  for (let i = 1; i < MAX_NEW_ROWS_PER_DAY; i++) await post(env, {...crash, place: `src/flood.rs:${i}`});
  assert.deepEqual(await post(env, {...crash, place: 'src/new.rs:1'}), {ok: false});
  assert.deepEqual(await post(env, crash), {ok: true});
  assert.equal(rows(db).length, MAX_NEW_ROWS_PER_DAY);
  assert.deepEqual(await post(env, {...crash, place: 'src/new.rs:1'}, later(1)), {ok: true});
});

test('crash totals expire with everything else', async () => {
  const db = createD1();
  await post({DB: db}, crash);
  await applyRetention(db, later(89));
  assert.equal(rows(db).length, 1);
  await applyRetention(db, later(90));
  assert.equal(rows(db).length, 0);
});

test('the route takes POST only', async () => {
  const env = {DB: createD1()};
  const get = await worker.fetch(new Request('https://reports.test/v1/crash'), env);
  assert.equal(get.status, 405);
  const sent = await worker.fetch(new Request('https://reports.test/v1/crash', {method: 'POST', body: JSON.stringify(crash)}), env);
  assert.deepEqual(await sent.json(), {ok: true});
});
