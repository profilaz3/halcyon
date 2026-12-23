// Crash reports. Halcyon sends one only when someone presses Send report, after
// showing them the same facts (docs/adr/0045-crash-reports.md). There is no
// installation token, so reports are added to totals and can't be tied together.

import {FORMATS, MAX_BODY, dayOf, validVersion} from './report.js';
import {GPUS, validCosmic, validDistro, validDistroVersion} from './details.js';

export const PARTS = {widgets: 'Widgets', settings: 'Settings', activity: 'Activity Island'};
const KEYS = 'cosmic,distro,distro_version,gpu,kind,package_format,part,place,schema,times,version';
const MAX_TIMES = 1000;
// Without a token nothing tells senders apart. This bounds what a flood of
// made-up reports can store; known crashes keep counting past it.
export const MAX_NEW_ROWS_PER_DAY = 500;

// A source file and line, such as src/settings/view/pages.rs:210.
export const validPlace = v => typeof v === 'string' && v.length <= 120
  && /^\w[\w.+-]*(?:\/\w[\w.+-]*){1,11}\.rs:[1-9]\d{0,5}$/.test(v);
const nullable = (v, test) => v === null || test(v);

export function validateCrash(body) {
  if (typeof body !== 'string' || body.length > MAX_BODY) throw Error('Invalid report');
  const v = JSON.parse(body);
  const ok = v && typeof v === 'object' && !Array.isArray(v) && Object.keys(v).sort().join(',') === KEYS
    && v.schema === 1 && v.kind === 'crash' && validVersion(v.version) && Object.hasOwn(PARTS, v.part)
    && nullable(v.place, validPlace) && Number.isSafeInteger(v.times) && v.times >= 1 && v.times <= MAX_TIMES
    && FORMATS.includes(v.package_format)
    && nullable(v.distro, validDistro) && nullable(v.distro_version, validDistroVersion) && nullable(v.cosmic, validCosmic)
    && nullable(v.gpu, g => Array.isArray(g) && g.length >= 1 && new Set(g).size === g.length
      && g.every(x => Object.hasOwn(GPUS, x)));
  if (!ok) throw Error('Invalid report');
  return v;
}

export async function applyCrash(db, v, now) {
  const distro = v.distro === null ? '' : [v.distro, v.distro_version].filter(Boolean).join(' ');
  const gpu = v.gpu === null ? '' : Object.keys(GPUS).filter(g => v.gpu.includes(g)).join('+');
  const key = [dayOf(now), v.version, v.part, v.place ?? '', v.package_format, distro, v.cosmic ?? '', gpu];
  const where = 'day = ?1 AND version = ?2 AND part = ?3 AND place = ?4 AND package_format = ?5 AND distro = ?6 AND cosmic = ?7 AND gpu = ?8';
  const [added, counted] = await db.batch([
    db.prepare(`INSERT INTO crashes (day, version, part, place, package_format, distro, cosmic, gpu, reports, times)
      SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, 0
      WHERE (SELECT COUNT(*) FROM crashes WHERE day = ?1) < ${MAX_NEW_ROWS_PER_DAY}
      ON CONFLICT DO NOTHING`).bind(...key),
    db.prepare(`UPDATE crashes SET reports = reports + 1, times = times + ?9 WHERE ${where}`).bind(...key, v.times),
  ]);
  return {ok: added.success && counted.meta.changes === 1};
}

// The most reported crashes over the window, for the public page.
export async function crashSummary(db, from, to) {
  const {results} = await db.prepare(`SELECT version, part, place, SUM(reports) AS reports, SUM(times) AS times, MAX(day) AS last
    FROM crashes WHERE day BETWEEN ?1 AND ?2 GROUP BY version, part, place
    ORDER BY reports DESC, last DESC, version DESC, place LIMIT 50`).bind(from, to).all();
  return results;
}
