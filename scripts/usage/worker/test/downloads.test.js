import test from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {installerSnapshot} from '../src/downloads.js';
import {maintain} from '../src/stats.js';
import {createD1} from './d1.js';

const now = new Date('2026-12-16T19:00:00Z');
const day = '2026-12-16T17:19:52Z';
const asset = (id, name, download_count) => ({id, name, download_count, digest: 'sha256:' + 'a'.repeat(64), created_at: day});
const release = {id: 485178007, tag_name: 'v0.9.0', published_at: day, assets: [
  asset(891566391, 'cosmic-ext-halcyon-0.9.0-1.fc43.x86_64.rpm', 9),
  asset(891566486, 'cosmic-ext-halcyon-0.9.0-1.fc44.x86_64.rpm', 9),
  asset(891566575, 'cosmic-ext-halcyon_0.9.0_amd64.deb', 4),
  asset(4, 'cosmic-ext-halcyon-islands_0.9.0_amd64.deb', 4),
  asset(5, 'cosmic-ext-halcyon_0.9.0_amd64.deb.sha256', 2),
  asset(6, 'halcyon-0.9.0-rpm-repository.tar.gz', 6),
  asset(7, 'cosmic-ext-halcyon-0.8.5-1.fc43.x86_64.rpm', 7),
  asset(8, 'cosmic-ext-halcyon-0.9.0-1.fc44.x86_64.rpm.sha256', 2),
]};
const run = {id: 49866608141, status: 'completed', conclusion: 'success', event: 'workflow_dispatch',
  head_branch: 'main', head_sha: 'b'.repeat(40), created_at: '2026-12-16T18:02:13Z'};
const manifest = {version: 3, targets: {'43': {package: '43/' + release.assets[0].name}, '44': {package: release.assets[1].name}}};
const sha256 = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');
const distribution = {
  format: 'halcyon-apt-distribution', version: 1,
  releases: [{tag: release.tag_name, assets: Object.fromEntries(release.assets.slice(0, 3)
    .map(a => [a.name, {kind: a.name.endsWith('.deb') ? 'main-deb' : 'main-rpm', sha256: a.digest.slice(7)}]))}],
  rpm_repository: {tag: release.tag_name, manifest_sha256: sha256(manifest)},
};
function github({releases = [release], runs = [run], inputs = distribution, rpm = manifest, calls = []} = {}) {
  return async url => {
    calls.push(url);
    if (url.includes('/releases?')) return Response.json(releases);
    if (url.includes('/actions/workflows/apt-publish.yml/runs?')) return Response.json({total_count: runs.length, workflow_runs: runs});
    if (url.endsWith('/scripts/apt/distribution.json')) return Response.json(inputs);
    if (url.endsWith('/rpm/release.json')) return Response.json(rpm);
    throw Error('Unexpected URL ' + url);
  };
}

test('launch receipts count only the three installers and never fetch a package', async () => {
  const calls = [];
  const db = createD1();
  const report = await maintain(db, now, {fetchImpl: github({calls})});
  const downloads = report.installer_downloads;
  assert.equal(calls.length, 2);
  assert.ok(calls.every(url => url.startsWith('https://api.github.com/')));
  assert.equal(downloads.total, 22);
  assert.equal(downloads.checks, 16);
  assert.equal(downloads.unclassified, 6);
  assert.equal(downloads.checks_incomplete, false);
  assert.deepEqual(downloads.assets.map(a => [a.label, a.total, a.checks, a.unclassified]),
    [['Pop!_OS', 4, 2, 2], ['Fedora 43', 9, 7, 2], ['Fedora 44', 9, 7, 2]]);
  assert.doesNotMatch(JSON.stringify(report), /891566575|49866608141|ledger|head_sha/);
});

test('deduct only successful pinned fetches, once per run, even after a retry', async () => {
  const next = {...run, id: 55, event: 'schedule', run_attempt: 2};
  const calls = [];
  const fetchImpl = github({runs: [next, next, run, {...next, id: 56, conclusion: 'failure'},
    {...next, id: 57, head_branch: 'test'}, {...next, id: 58, created_at: '2026-12-12T18:00:00Z'}], calls});
  const first = await installerSnapshot(release, null, now, fetchImpl);
  assert.equal(first.snapshot.checks_incomplete, false);
  assert.deepEqual(first.snapshot.assets.map(a => a.checks), [3, 9, 9]);
  const again = await installerSnapshot(release, first, now, fetchImpl);
  assert.deepEqual(again, first);
  assert.equal(calls.filter(url => url.endsWith('/distribution.json')).length, 1);
  assert.equal(calls.filter(url => url.endsWith('/rpm/release.json')).length, 1);
  const replaced = structuredClone(release);
  replaced.assets[0].id++;
  replaced.assets[0].download_count = 1;
  const refreshed = await installerSnapshot(replaced, again, now, fetchImpl);
  assert.equal(refreshed.snapshot.assets[1].checks, 0);
  assert.equal(refreshed.snapshot.assets[1].unclassified, 1);
});

test('missing or changed receipts never produce negative downloads or a false second RPM check', async () => {
  const runs = [{...run, id: 56}];
  const inputs = structuredClone(distribution);
  inputs.releases[0].assets[release.assets[0].name].sha256 = 'f'.repeat(64);
  delete inputs.rpm_repository;
  const result = await installerSnapshot(release, null, now, github({runs, inputs}));
  assert.deepEqual(result.snapshot.assets.map(a => a.checks), [3, 7, 8]);
  const mismatched = await installerSnapshot(release, null, now, github({runs, rpm: {version: 2}}));
  assert.equal(mismatched.snapshot.checks_incomplete, true);
  assert.equal(mismatched.snapshot.checks, 16);
  const lagging = structuredClone(release);
  lagging.assets[0].download_count = 0;
  const partial = await installerSnapshot(lagging, result, now, async () => new Response(null, {status: 429}));
  assert.equal(partial.snapshot.checks_incomplete, true);
  assert.deepEqual(partial.snapshot.assets.map(a => a.unclassified), [1, 0, 1]);
  const recovered = await installerSnapshot(release, partial, now, github({runs, inputs}));
  assert.deepEqual(recovered, result);
});

test('a same-day release replaces old metadata within an hour, a GitHub outage keeps the last snapshot', async () => {
  const db = createD1();
  const calls = [];
  const older = {tag_name: 'v0.8.5', published_at: '2026-12-07T02:00:00Z'};
  const before = await maintain(db, new Date('2026-12-16T16:20Z'), {fetchImpl: github({releases: [older]})});
  assert.equal(before.latest_release.version, '0.8.5');
  assert.equal(before.installer_downloads, null);
  const options = {fetchImpl: github({releases: [older, {...release, tag_name: 'v1.1.0', draft: true},
    {...release, tag_name: 'v1.2.0', prerelease: true}, release], calls})};
  const updated = await maintain(db, now, options);
  assert.equal(updated.latest_release.version, '0.9.0');
  await maintain(db, new Date(+now + 2000), options);
  assert.equal(calls.length, 2, 'do not poll per visitor or on a repeated hourly run');
  const outage = await maintain(db, new Date(+now + 3600000), {fetchImpl: async () => { throw Error('offline'); }});
  assert.deepEqual(outage.installer_downloads, updated.installer_downloads);
  assert.equal(outage.release_checked_at, now.toISOString());
  assert.notEqual(outage.generated_at, outage.release_checked_at);
  const newer = {id: 2, tag_name: 'v0.10.0', published_at: '2026-12-16T20:10Z',
    assets: [asset(9, 'cosmic-ext-halcyon_0.10.0_amd64.deb', 0)]};
  const after = await maintain(db, new Date(+now + 7200000), {fetchImpl: github({releases: [newer, release]})});
  assert.equal(after.installer_downloads.version, '0.10.0');
  assert.equal(after.installer_downloads.checks, 0);
  assert.equal(after.installer_downloads.total, 0);
});

test('a missing commit leaves only its own checks pending, and a missing page stays flagged', async () => {
  const runs = [{...run, id: 61, head_sha: 'e'.repeat(40)}, {...run, id: 60}];
  const fetchImpl = github({runs});
  const releaseWithTraffic = structuredClone(release);
  for (const asset of releaseWithTraffic.assets) asset.download_count += 20;
  const missing = await installerSnapshot(releaseWithTraffic, null, now, async url => {
    if (url.includes(runs[0].head_sha)) return new Response(null, {status: 404});
    return fetchImpl(url);
  });
  assert.equal(missing.snapshot.checks, 21);
  assert.equal(missing.snapshot.checks_incomplete, true);
  const recovered = await installerSnapshot(releaseWithTraffic, missing, now, fetchImpl);
  assert.equal(recovered.snapshot.checks, 26);
  assert.equal(recovered.snapshot.checks_incomplete, false);
  const truncated = async url => url.includes('/workflows/')
    ? Response.json({workflow_runs: runs, total_count: 31}) : fetchImpl(url);
  const gap = await installerSnapshot(releaseWithTraffic, null, now, truncated);
  assert.equal(gap.snapshot.checks_incomplete, true);
  assert.equal((await installerSnapshot(releaseWithTraffic, gap, now, truncated)).snapshot.checks_incomplete, true);
});

test('an unseen future release counts one fetch per pinned file plus only its v3 RPM targets', async () => {
  const next = structuredClone(release);
  next.id = 900;
  next.tag_name = 'v1.0.0';
  for (const file of next.assets) file.name = file.name.replace('0.9.0', '1.0.0');
  const target = {version: 3, targets: {'44': {package: next.assets[1].name}}};
  const inputs = JSON.parse(JSON.stringify(distribution).replaceAll('0.9.0', '1.0.0'));
  inputs.rpm_repository.manifest_sha256 = sha256(target);
  const current = await installerSnapshot(next, null, now, github({inputs, rpm: target}));
  assert.deepEqual(current.snapshot.assets.map(a => a.checks), [1, 1, 2]);
  const legacy = {version: 2};
  inputs.rpm_repository.manifest_sha256 = sha256(legacy);
  const prior = await installerSnapshot(next, null, now, github({inputs, rpm: legacy}));
  assert.deepEqual(prior.snapshot.assets.map(a => a.checks), [1, 1, 1]);
  assert.equal((await installerSnapshot(next, null, now, github())).snapshot.checks, 0);
});
