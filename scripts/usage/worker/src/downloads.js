// Only public metadata. Loading the dashboard must never download an installer.
export const REPO = 'https://api.github.com/repos/profilaz3/halcyon';
export async function metadata(fetchImpl, url) {
  const response = await fetchImpl(url, {
    headers: {'User-Agent': 'halcyon-reports', Accept: 'application/json'},
    signal: AbortSignal.timeout(8000),
  });
  if (!response.ok) throw Error('Metadata unavailable');
  return response;
}

// Receipts for the 0.9.0 launch. GitHub asset IDs prevent these deductions
// following a replaced file. See README for the audit and the 5 workflow reads.
const LAUNCH = {release: 485178007, run: 49866608141, checks: {891566575: 2, 891566391: 7, 891566486: 7}};

function packages(release) {
  const version = release.tag_name.replace(/^v/, '');
  return release.assets.flatMap(asset => {
    const {name, id, download_count: total} = asset;
    if (!Number.isSafeInteger(id) || !Number.isSafeInteger(total) || total < 0) return [];
    if (name === 'cosmic-ext-halcyon_' + version + '_amd64.deb') {
      return [{asset, format: 'deb', label: 'Pop!_OS', total}];
    }
    const rpm = /^cosmic-ext-halcyon-(\d+\.\d+\.\d+)-\d+\.fc(\d+)\.x86_64\.rpm$/.exec(name);
    return rpm && rpm[1] === version ? [{asset, format: 'rpm', label: 'Fedora ' + rpm[2], total}] : [];
  }).sort((a, b) => a.format.localeCompare(b.format) || a.label.localeCompare(b.label));
}

// Only credit the second RPM fetch for the v3 repository that references the
// GitHub binaries. Versions 1 and 2 served their own copies from Pages.
async function rpmTargets(fetchImpl, pin) {
  const response = await metadata(fetchImpl, 'https://profilaz3.github.io/halcyon/rpm/release.json');
  const bytes = await response.arrayBuffer();
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  const hex = Array.from(new Uint8Array(digest), b => b.toString(16).padStart(2, '0')).join('');
  if (hex !== pin.manifest_sha256) throw Error('Different RPM deployment');
  const manifest = JSON.parse(new TextDecoder().decode(bytes));
  return new Set(manifest.version === 3
    ? Object.values(manifest.targets).map(t => t.package.split('/').at(-1)) : []);
}

async function renewalPins(fetchImpl, sha, tag) {
  const url = 'https://raw.githubusercontent.com/profilaz3/halcyon/' + sha + '/scripts/apt/distribution.json';
  const data = await (await metadata(fetchImpl, url)).json();
  if (data.format !== 'halcyon-apt-distribution' || data.version !== 1) throw Error('Unknown publisher');
  const pinned = data.releases.find(r => r.tag === tag);
  const rpm = data.rpm_repository;
  const extra = pinned && rpm?.tag === tag ? await rpmTargets(fetchImpl, rpm) : new Set();
  return {pinned, extra};
}

// A successful renewal reads all packages in that commit's distribution
// once in prepare, then checks the pinned v3 RPMs again during staging.
// A cancelled run, failed attempt or a day on the calendar proves nothing.
async function recordRenewals(fetchImpl, release, files, ledger) {
  const since = release.published_at.slice(0, 10);
  const url = REPO + '/actions/workflows/apt-publish.yml/runs?branch=main&status=success&per_page=30&created=%3E%3D' + since;
  const {workflow_runs: runs, total_count: total} = await (await metadata(fetchImpl, url)).json();
  const commits = new Map();
  // If the outage covered more than a page of runs, don't silently clear
  // that gap on the next poll just because we recognize the newest runs.
  if (total > runs.length && !runs.some(run => ledger.runs.includes(run.id))) ledger.gap = true;
  let incomplete = Boolean(ledger.gap);
  for (const run of runs) {
    if (run.status !== 'completed' || run.conclusion !== 'success' || run.head_branch !== 'main'
      || !['workflow_dispatch', 'schedule'].includes(run.event) || !Number.isSafeInteger(run.id)
      || !/^[a-f0-9]{40}$/.test(run.head_sha) || !(Date.parse(run.created_at) >= Date.parse(release.published_at))
      || ledger.runs.includes(run.id)) continue;
    if (!commits.has(run.head_sha)) {
      // Bound work after an outage. The next refresh can pick up missed runs.
      if (commits.size === 4) { incomplete = true; continue; }
      const pins = await renewalPins(fetchImpl, run.head_sha, release.tag_name).catch(() => null);
      commits.set(run.head_sha, pins);
    }
    const pins = commits.get(run.head_sha);
    if (!pins) { incomplete = true; continue; }
    const {pinned, extra} = pins;
    for (const {asset, format} of files) {
      const pin = pinned?.assets[asset.name];
      if (pin?.kind !== 'main-' + format || !pin.sha256 || 'sha256:' + pin.sha256 !== asset.digest
        || !(Date.parse(asset.created_at) <= Date.parse(run.created_at))) continue;
      ledger.checks[asset.id] = (ledger.checks[asset.id] || 0) + 1 + Number(extra.has(asset.name));
    }
    ledger.runs.push(run.id);
  }
  return !incomplete;
}

// Keep the ledger internal to D1. Public output has counts and labels only.
// We can subtract a lower bound on automated reads, never count people.
export async function installerSnapshot(release, previous, now, fetchImpl) {
  if (!Array.isArray(release.assets) || !Number.isSafeInteger(release.id)) return null;
  const files = packages(release);
  if (!files.length) return null;
  const ledger = previous?.release === release.id ? structuredClone(previous.ledger)
    : release.id === LAUNCH.release ? {runs: [LAUNCH.run], checks: {...LAUNCH.checks}}
    : {runs: [], checks: {}};
  let complete = false;
  try {
    complete = await recordRenewals(fetchImpl, release, files, ledger);
  } catch (_) { /* Keep confirmed receipts when Actions or Pages is unavailable. */ }
  const assets = files.map(({asset, format, label, total}) => {
    const verified = ledger.checks[asset.id] || 0;
    if (verified > total) complete = false; // GitHub counters can lag a run.
    const checks = Math.min(total, verified);
    return {format, label, total, checks, unclassified: total - checks};
  });
  const sum = key => assets.reduce((n, a) => n + a[key], 0);
  return {release: release.id, ledger, snapshot: {
    version: release.tag_name.replace(/^v/, ''), checked_at: now.toISOString(),
    checks_incomplete: !complete, assets, total: sum('total'), checks: sum('checks'), unclassified: sum('unclassified'),
  }};
}
