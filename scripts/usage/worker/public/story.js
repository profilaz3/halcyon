// What the page says about /api/summary.json. No drawing here, so it can be tested.
const DAY = 864e5;
const parseDay = s => new Date(s + 'T00:00:00Z');
const format = options => { const f = new Intl.DateTimeFormat('en-GB', {...options, timeZone: 'UTC'}); return s => f.format(parseDay(s)); };
export const shortDay = format({day: 'numeric', month: 'short'});
export const longDay = s => format({weekday: 'long', day: 'numeric', month: 'long'})(s).replace(',', '');
export const count = new Intl.NumberFormat('en-US').format;
export const percent = v => (v > 0 && v < .01 ? '<1' : Math.round(v * 100)) + '%';
export const plural = (n, one, many = one + 's') => count(n) + ' ' + (n === 1 ? one : many);
export const list = names => names.length < 2 ? names.join('') : names.slice(0, -1).join(', ') + ' and ' + names.at(-1);

// The summary is rebuilt every hour.
export const late = (summary, now = new Date()) => now - Date.parse(summary.generated_at) >= 2 * 3600000;

// Days follow UTC, on any clock.
export const utcDay = (now = new Date()) => now.toISOString().slice(0, 10);

// Where the daily numbers come from. Our own tests start switched off.
export const OFF = ['ours'];
const chosen = (summary, off) => summary.origins.filter(o => !off.includes(o.key));
const sum = (parts, pick) => parts.reduce((n, part) => n + pick(part), 0);

// How many so far today. Nothing until the first update of a new day.
export function today(summary, off = OFF, now) {
  return summary.today === utcDay(now) ? sum(chosen(summary, off), o => o.today) : null;
}

// Complete days only: today is still being counted.
export function activity(summary, off = OFF) {
  const parts = chosen(summary, off), size = summary.origins[0].active.length;
  return summary.days.slice(summary.days.length - size).map((date, i) => ({date,
    active: sum(parts, o => o.active[i]), first: sum(parts, o => o.new[i]), before: i ? sum(parts, o => o.active[i - 1]) : null,
    origins: summary.origins.map(o => o.active[i]),
    releases: summary.releases.filter(r => r.date === date).map(r => r.version)}));
}

export function describeDay(day, now) {
  const yesterday = parseDay(utcDay(now)) - parseDay(day.date) === DAY;
  const change = day.before === null ? null : day.active - day.before;
  const detail = [
    yesterday && longDay(day.date),
    change !== null && (change ? count(Math.abs(change)) + (change > 0 ? ' more' : ' fewer') + ' than the day before' : 'the same as the day before'),
    day.first && plural(day.first, 'new computer'),
    day.releases.length && list(day.releases) + ' came out',
  ].filter(Boolean).join(' · ');
  return {
    line: (day.active === 1 ? 'computer' : 'computers') + ' ran Halcyon ' + (yesterday ? 'yesterday' : 'on ' + longDay(day.date)),
    detail: detail.charAt(0).toUpperCase() + detail.slice(1),
  };
}

const share = (on, of) => of ? on / of : 0;
const ranked = (items, of) => items.filter(i => i.count).map(i => ({name: i.name, count: i.count, of, share: share(i.count, of)}))
  .sort((a, b) => b.count - a.count);
const total = items => items.reduce((n, i) => n + i.count, 0);
// Setting shares leave out computers that couldn't report the setting.
const known = items => items.filter(i => i.key !== 'unknown');

export function desktop(summary) {
  const f = summary.features;
  if (!f?.widgets?.known) return null;
  const widgets = ranked(f.widgets.items.map(w => ({...w, count: w.on})), f.widgets.known);
  const styles = known(f.theme_style || []), effects = known(f.wallpaper_effect || []).filter(e => e.key !== 'off');
  const extras = f.switches.filter(s => s.on).map(s => ({name: s.name, count: s.on, of: s.known, share: share(s.on, s.known)}))
    .sort((a, b) => b.share - a.share);
  const top = widgets.slice(0, 3).map(w => w.name);
  return {computers: f.widgets.known, widgets, extras, styles: ranked(styles, total(styles)), effects: effects.filter(e => e.count).map(e => e.name),
    title: top.length ? list(top) + (top.length === 1 ? ' is' : ' are') + ' on the most desktops.' : 'Nobody shows a widget yet.'};
}

export function updates(summary) {
  const latest = summary.latest_release;
  if (!latest) return null;
  const releases = summary.releases.filter(r => !r.baseline).slice(0, 5)
    .map(r => ({version: r.version, date: r.date, days: r.days_to_half}));
  const week = summary.by_segment.all.windows[7], running = week.adoption?.current ?? 0;
  const half = releases.find(r => r.version === latest.version)?.days ?? null;
  const d = summary.installer_downloads;
  return {
    latest, releases,
    title: half === null ? `Halcyon ${latest.version} is out, and ${percent(share(running, week.active))} already run it.`
      : `Half of everyone was on Halcyon ${latest.version} ` + (half === 0 ? 'the day it came out.' : `within ${half === 1 ? 'a day' : plural(half, 'day')}.`),
    adoption: `${count(running)} of the ${plural(week.active, 'computer')} seen in the last 7 days ${running === 1 ? 'runs' : 'run'} it.`,
    downloads: d?.version === latest.version
      ? `People and update tools downloaded it from GitHub ${plural(d.unclassified, 'time')}${d.checks ? `, not counting ${plural(d.checks, 'test')} of our own` : ''}.` : '',
  };
}

// Version shares per day: the newest four by name, everything older together.
export function versions(summary, limit = 30, named = 4) {
  const {names, counts} = summary.by_segment.all.versions;
  const from = Math.max(0, summary.days.length - limit), days = summary.days.slice(from);
  const seen = names.filter(n => counts[n].slice(from).some(Boolean));
  const top = seen.filter(n => /^\d/.test(n)).slice(0, named), rest = seen.filter(n => !top.includes(n));
  const series = top.map(name => ({name, values: counts[name].slice(from)}));
  if (rest.length) series.push({name: 'Older', older: true, values: days.map((_, i) => rest.reduce((n, r) => n + counts[r][from + i], 0))});
  const totals = days.map((_, i) => series.reduce((n, s) => n + s.values[i], 0));
  return {days, series: series.map(s => ({...s, shares: s.values.map((v, i) => share(v, totals[i]))})), totals};
}

// Weekly groups added together: of everyone who could have reached week n, how many did.
export function staying(summary) {
  const cohorts = summary.cohorts;
  if (!cohorts.length) return null;
  const weeks = Math.max(0, ...cohorts.map(c => c.rates.length));
  const points = [];
  for (let week = 0; week < weeks; week++) {
    const reached = cohorts.filter(c => c.rates[week] != null);
    const of = reached.reduce((n, c) => n + c.size, 0), stayed = Math.round(reached.reduce((n, c) => n + c.size * c.rates[week], 0));
    if (of) points.push({week, stayed, of, share: stayed / of});
  }
  const month = points.find(p => p.week === 4);
  return {points, title: month ? `${percent(month.share)} are still here four weeks later.` : 'How many people stay.'};
}

export function places(summary) {
  const rows = summary.by_segment.all.countries.filter(c => c.key !== 'unknown');
  if (!rows.length) return null;
  const several = rows.filter(c => c.count > 1), one = rows.filter(c => c.count === 1).map(c => c.name);
  const of = total(rows);
  return {title: `Halcyon runs in ${plural(rows.length, 'country', 'countries')}.`, top: ranked(several, of), one};
}

export function computers(summary) {
  const sys = summary.details?.system;
  if (!sys) return null;
  const family = name => name.replace(/ [\d.]+$/, ''), families = new Map();
  for (const d of known(sys.distro)) families.set(family(d.name), (families.get(family(d.name)) || 0) + d.count);
  const [name, n] = [...families].sort((a, b) => b[1] - a[1])[0] || [];
  const methods = known(summary.by_segment.all.install_methods);
  return {title: name ? `${percent(share(n, total(known(sys.distro))))} run ${name}.` : 'What it runs on.', groups: [
    ['System', ranked(known(sys.distro), total(known(sys.distro)))],
    ['COSMIC', ranked(known(sys.cosmic), total(known(sys.cosmic)))],
    ['Graphics', ranked(known(sys.gpu), sys.reported)],
    ['Installed from', ranked(methods, total(methods))],
  ].filter(([, rows]) => rows.length)};
}

export function problems(summary) {
  const d = summary.details;
  if (!d?.problems) return null;
  return {title: `${count(d.problems.clean)} of ${plural(d.reported, 'computer')} had no problems in four weeks.`,
    items: ranked(d.problems.items.map(p => ({name: p.name, count: p.installations})), d.reported), crashes: summary.crashes || []};
}

const PARTS = {widgets: 'Widgets', settings: 'Settings', activity: 'Activity Island'};
export const crashRow = c => [c.place || 'Not known', PARTS[c.part], c.version, count(c.reports)];

// Everything the summary publishes, one table each.
export function tables(summary) {
  const all = summary.by_segment.all, f = summary.features, d = summary.details, out = [];
  const add = (name, note, head, rows) => { if (rows?.length) out.push({name, note, head, rows}); };
  const shares = (items, of) => items?.map(i => [i.name, count(i.count), percent(share(i.count, of ?? total(items)))]);
  const four = 'Last 28 days.';
  add('Day by day', 'Complete days, in UTC, without our own tests.', ['Day', 'Computers', 'New', 'Released'],
    summary.days.map((x, i) => [shortDay(x), count(all.active[i]), count(all.new[i]), summary.releases.filter(r => r.date === x).map(r => r.version).join(', ')]).reverse());
  add('Countries by day', 'A country is named once three computers were seen there in the last 28 days. Our own tests aren’t in any other table.',
    ['Day', ...summary.origins.map(o => o.name)], activity(summary).map(x => [shortDay(x.date), ...x.origins.map(count)]).reverse());
  const v = versions(summary, 90, Infinity);
  add('Versions', 'Computers on each version, by day.', ['Day', ...v.series.map(s => s.name)],
    v.days.map((x, i) => [shortDay(x), ...v.series.map(s => count(s.values[i]))]).reverse());
  add('Releases', 'Days until half of the computers ran the release or a newer one.', ['Release', 'Out', 'Days'],
    summary.releases.filter(r => !r.baseline).map(r => [r.version, shortDay(r.date), r.days_to_half ?? 'Not yet']));
  const weeks = Math.max(0, ...summary.cohorts.map(c => c.rates.length));
  add('Weekly groups', 'Of the computers first seen in a week, how many were seen again in later weeks.',
    ['First seen', 'Computers', ...Array.from({length: weeks}, (_, w) => 'Week ' + w)],
    summary.cohorts.map(c => [shortDay(c.start), count(c.size), ...Array.from({length: weeks}, (_, w) => c.rates[w] == null ? '' : percent(c.rates[w]))]));
  add('How often', 'Days each computer ran Halcyon in the last 28 days.', ['Days', 'Computers', 'Share'], shares(all.frequency));
  add('Widgets', four, ['Widget', 'Computers', 'Share'], shares(f?.widgets?.items.map(i => ({...i, count: i.on})), f?.widgets?.known));
  add('Features', four, ['Feature', 'On', 'Of'], f?.switches?.map(s => [s.name, count(s.on), count(s.known)]));
  add('Widget styles', four, ['Style', 'Computers', 'Share'], shares(f?.theme_style));
  add('Wallpaper effects', four, ['Effect', 'Computers', 'Share'], shares(f?.wallpaper_effect));
  add('Settings pages', four, ['Page', 'Computers', 'Times opened'], d?.pages?.map(p => [p.name, count(p.installations), count(p.count)]));
  add('First setup', four, ['Step', 'Reached', 'Skipped'], d?.setup?.steps?.map(s => [s.name, count(s.installations), count(s.skipped)]));
  add('How setup ended', four, ['Result', 'Computers'], d?.setup?.outcomes?.map(o => [o.name, count(o.installations)]));
  add('Problems', four, ['Problem', 'Computers', 'Times'], d?.problems?.items.map(p => [p.name, count(p.installations), count(p.count)]));
  add('Crash reports', 'Sent by people in the last 28 days.', ['Where', 'Part', 'Version', 'Reports', 'Times', 'Last'],
    (summary.crashes || []).map(c => [...crashRow(c), count(c.times), shortDay(c.last)]));
  add('Countries', 'Where each computer was first seen.', ['Country', 'Computers', 'Share'], shares(all.countries));
  add('Systems', four, ['System', 'Computers', 'Share'], shares(d?.system?.distro));
  add('COSMIC', four, ['Version', 'Computers', 'Share'], shares(d?.system?.cosmic));
  add('Graphics', 'A computer can have more than one.', ['Maker', 'Computers', 'Share'], shares(d?.system?.gpu, d?.system?.reported));
  add('Displays', four, ['Displays', 'Computers', 'Share'], shares(d?.system?.displays));
  add('Largest display', four, ['Size', 'Computers', 'Share'], shares(d?.system?.resolution));
  add('Running time', 'Hours Halcyon ran, per daily report.', ['Hours', 'Reports', 'Share'], shares(d?.runtime?.buckets));
  add('Installed from', four, ['Package', 'Computers', 'Share'], shares(all.install_methods));
  const g = summary.installer_downloads;
  add('Downloads', g && `Halcyon ${g.version} on GitHub. The rest can include bots and automatic updates.`, ['File', 'All', 'Our tests', 'The rest'],
    g?.assets.map(a => [a.label, count(a.total), count(a.checks), count(a.unclassified)]));
  const s = summary.sharing;
  add('Sharing', 'Choices seen in the last 90 days.', ['Usage sharing', 'Computers', 'Share'],
    s && s.on + s.off ? shares([{name: 'On', count: s.on}, {name: 'Off', count: s.off}]) : []);
  return out;
}
