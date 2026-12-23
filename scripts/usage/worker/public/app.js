// Halcyon's public page. Plain JS and SVG; reads /api/summary.json only.
import * as story from './story.js';

const $ = id => document.getElementById(id);
const html = (tag, text, cls) => { const e = document.createElement(tag); if (text !== undefined) e.textContent = text; if (cls) e.className = cls; return e; };
const svg = (tag, attrs, parent) => {
  const e = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  parent?.appendChild(e);
  return e;
};
const label = (parent, x, y, text, attrs = {}) => { const e = svg('text', {x, y, ...attrs}, parent); e.textContent = text; return e; };
const calm = matchMedia('(prefers-reduced-motion: reduce)');
let data = null;

// Tooltip: rows are [name, value, color].
const tip = $('tip');
function showTip(x, y, title, rows) {
  tip.replaceChildren(html('div', title), ...rows.map(([name, value, color]) => {
    const row = html('p'), key = html('span');
    if (color) { const swatch = html('i'); swatch.style.background = color; key.append(swatch); }
    key.append(name);
    row.append(key, html('b', value));
    return row;
  }));
  tip.hidden = false;
  tip.style.left = Math.max(8, Math.min(innerWidth - tip.offsetWidth - 8, x + 14)) + 'px';
  tip.style.top = Math.max(8, y - tip.offsetHeight - 14) + 'px';
}
const hideTip = () => { tip.hidden = true; };

// One stop for Tab, then arrows move along the days. Pointing does the same.
function explore(target, {name, days, index, describe, show, leave}) {
  const last = days - 1;
  let at = last;
  Object.entries({tabindex: 0, role: 'slider', 'aria-label': name, 'aria-valuemin': 1, 'aria-valuemax': days})
    .forEach(([k, v]) => target.setAttribute(k, v));
  const go = (i, event) => {
    at = i;
    target.setAttribute('aria-valuenow', i + 1);
    target.setAttribute('aria-valuetext', describe(i));
    show?.(i, event);
  };
  const end = () => { go(last); leave?.(); };
  const point = e => go(Math.max(0, Math.min(last, index(e.clientX))), e);
  target.onpointermove = target.onpointerdown = point;
  target.onpointerleave = target.onblur = end;
  target.onfocus = () => target.matches(':focus-visible') && go(at, true);
  target.onkeydown = e => {
    if (e.key === 'Escape') return end();
    const to = {ArrowLeft: at - 1, ArrowDown: at - 1, ArrowRight: at + 1, ArrowUp: at + 1, Home: 0, End: last}[e.key];
    if (to === undefined) return;
    e.preventDefault();
    go(Math.max(0, Math.min(last, to)), true);
  };
  end();
}

// A curve through every value that never rises above or dips below its neighbors.
function wave(points) {
  const n = points.length, slope = [], tangent = [];
  for (let i = 0; i < n - 1; i++) slope[i] = (points[i + 1][1] - points[i][1]) / (points[i + 1][0] - points[i][0]);
  for (let i = 0; i < n; i++) {
    const a = slope[i - 1], b = slope[i];
    tangent[i] = a === undefined || b === undefined || a * b <= 0 ? 0 : 2 * a * b / (a + b);
  }
  return points.map(([x, y], i) => {
    if (!i) return `M${x},${y}`;
    const [px, py] = points[i - 1], third = (x - px) / 3;
    return `C${px + third},${py + tangent[i - 1] * third} ${x - third},${y - tangent[i] * third} ${x},${y}`;
  }).join('');
}

// The parts of the daily numbers that are switched off, by key.
const off = new Set(story.OFF);
function origins() {
  $('from').hidden = !data.days.length;
  $('from').replaceChildren($('from').querySelector('legend'), ...data.origins.map(o => {
    const button = html('button');
    button.type = 'button';
    button.setAttribute('aria-pressed', !off.has(o.key));
    button.append(html('span', o.name), html('b'));
    button.onclick = () => {
      off.has(o.key) ? off.delete(o.key) : off.add(o.key);
      button.setAttribute('aria-pressed', !off.has(o.key));
      today();
      sea(true);
    };
    return button;
  }));
}

function today() {
  const number = story.today(data, [...off]);
  $('today').hidden = number === null;
  if (number !== null) $('today-number').textContent = story.count(number);
}

let level = null; // Where the water stands, to move it from there.
function sea(move) {
  const box = $('sea'), days = story.activity(data, [...off]), width = box.clientWidth, height = box.clientHeight;
  box.replaceChildren();
  document.querySelector('.axis').hidden = !days.length;
  if (!days.length) {
    $('line').textContent = 'The first full day is still being counted.';
    return;
  }
  const root = svg('svg', {width, height, 'aria-hidden': 'true'}, box);
  const top = 104, peak = Math.max(1, ...days.map(d => d.active)), last = days.length - 1;
  document.documentElement.style.setProperty('--digits', story.count(peak).length);
  const x = i => last ? i / last * width : width / 2, y = v => height - v / peak * (height - top);
  const water = svg('path', {fill: 'url(#water)'}, root), crest = svg('path', {fill: 'none', stroke: '#d6cfff', 'stroke-width': 3}, root);
  const target = days.map(d => y(d.active)), from = level?.length === days.length ? level : days.map(() => height);
  const draw = t => {
    level = target.map((to, i) => from[i] + (to - from[i]) * t);
    const line = wave((last ? level : [level[0], level[0]]).map((at, i) => [last ? x(i) : i * width, at]));
    crest.setAttribute('d', line);
    water.setAttribute('d', `${line}L${width},${height}L0,${height}Z`);
  };
  const tens = 10 ** Math.floor(Math.log10(Math.max(2, peak) / 2)), step = [5, 2, 1].find(n => n * tens <= Math.max(2, peak) / 2) * tens;
  for (let v = step; v < peak; v += step) {
    svg('line', {x1: 0, x2: width, y1: y(v), y2: y(v), stroke: '#fff', 'stroke-opacity': .16}, root);
    label(root, 12, y(v) - 6, story.count(v));
  }
  let free = width - 4;
  for (let i = last; i >= 0; i--) {
    if (!days[i].releases.length) continue;
    // Above the crest on both sides, so the water never runs through the name.
    const crestTop = Math.min(...days.slice(Math.max(0, i - 1), i + 2).map(d => y(d.active)));
    const text = label(root, 0, crestTop - 14, days[i].releases.join(', '), {class: 'release', 'text-anchor': 'middle'});
    const half = text.getComputedTextLength() / 2, at = Math.min(x(i), free - half);
    if (at - half < 0 || x(i) - at > half + 8) { text.remove(); continue; }
    text.setAttribute('x', at);
    svg('circle', {cx: x(i), cy: y(days[i].active), r: 4.5, fill: '#ffc48c'}, root);
    free = at - half - 10;
  }
  const mark = svg('line', {y2: height, stroke: '#fff', 'stroke-opacity': .5, 'stroke-width': 1.5}, root);
  const dot = svg('circle', {r: 6, fill: '#fff', stroke: '#3a2ba6', 'stroke-width': 3}, root);
  const size = width < 520 ? 84 : 116, bird = svg('g', {class: 'bird'}, root);
  svg('use', {href: '#bird', width: size, height: size * 2 / 3}, bird);
  // The bird's beak points at the chosen day, above the water and the release
  // names. It turns around to stay in view on the left.
  const land = i => {
    const left = x(i) > size + 12, from = left ? x(i) - size - 10 : x(i), to = left ? x(i) : x(i) + size + 10;
    const highest = Math.min(...days.filter((_, k) => x(k) >= from - 20 && x(k) <= to + 20).map(d => y(d.active)));
    bird.style.transform = `translate(${left ? from : to}px, ${Math.max(0, highest - size * 2 / 3 - 26)}px) scaleX(${left ? 1 : -1})`;
    for (const [k, v] of Object.entries({x1: x(i), x2: x(i), y1: y(days[i].active)})) mark.setAttribute(k, v);
    dot.setAttribute('cx', Math.min(width - 8, Math.max(8, x(i))));
    dot.setAttribute('cy', y(days[i].active));
  };
  const say = i => story.describeDay(days[i]);
  explore(box, {
    name: 'Computers each day', days: days.length,
    index: at => Math.round((at - box.getBoundingClientRect().left) / width * last),
    describe: i => `${days[i].date}: ${days[i].active} ${say(i).line}. ${say(i).detail}`,
    show: i => {
      const {line, detail} = say(i);
      $('number').textContent = story.count(days[i].active);
      $('line').textContent = line;
      $('detail').textContent = detail;
      $('from').querySelectorAll('b').forEach((b, k) => { b.textContent = story.count(days[i].origins[k]); });
      land(i);
    },
  });
  $('first-day').textContent = story.shortDay(days[0].date);
  $('last-day').textContent = story.shortDay(days[last].date);
  if (!move || calm.matches) return draw(1);
  const start = performance.now(), grow = now => {
    const t = Math.min(1, Math.max(0, now - start) / 900);
    draw(1 - (1 - t) ** 3);
    if (t < 1 && water.isConnected) requestAnimationFrame(grow);
  };
  draw(0);
  requestAnimationFrame(grow);
}

function bars(list, rows) {
  list.replaceChildren(...rows.map(r => {
    const row = html('li'), bar = html('i');
    bar.style.setProperty('--share', r.share * 100 + '%');
    row.append(html('span', r.name), html('b', story.percent(r.share)), bar);
    row.onpointermove = e => showTip(e.clientX, e.clientY, r.name, [['Computers', `${story.count(r.count)} of ${story.count(r.of)}`]]);
    row.onpointerleave = hideTip;
    return row;
  }));
}

function versionChart() {
  const box = $('versions'), {days, series, totals} = story.versions(data), width = box.clientWidth, height = 260;
  const color = s => `var(--${s.older ? 'older' : 'v' + series.indexOf(s)})`;
  $('versions-key').replaceChildren(...series.map(s => { const e = html('span'), i = html('i'); i.style.background = color(s); e.append(i, s.name); return e; }));
  box.replaceChildren();
  if (!days.length || !series.length) return;
  const right = 96, bottom = height - 26, last = days.length - 1, w = width - right;
  const x = i => last ? i / last * w : w, y = v => 4 + (1 - v) * (bottom - 4);
  const root = svg('svg', {width, height, 'aria-hidden': 'true'}, box);
  let below = days.map(() => 0);
  for (const s of [...series].reverse()) {
    const above = below.map((v, i) => v + s.shares[i]);
    const line = values => values.map((v, i) => `${x(i)},${y(v)}`);
    svg('path', {d: `M${line(above).join('L')}L${line(below).reverse().join('L')}Z`, stroke: 'var(--page)', 'stroke-width': 2, 'stroke-linejoin': 'round'}, root).style.fill = color(s);
    if (s.shares[last] >= .09) label(root, w + 12, y((above[last] + below[last]) / 2) + 5, `${s.name}  ${story.percent(s.shares[last])}`, {class: 'end'});
    below = above;
  }
  const ends = [[0, 'start'], [last, 'end']], middle = Math.round(last / 2);
  if (w > 320 && last > 6) ends.push([middle, 'middle']);
  for (const [i, anchor] of ends) label(root, x(i), height - 4, story.shortDay(days[i]), {'text-anchor': anchor});
  const line = svg('line', {y1: 4, y2: bottom, stroke: 'var(--ink)', 'stroke-width': 1.5, visibility: 'hidden'}, root);
  const rows = i => series.filter(s => s.values[i]).map(s => [s.name, story.percent(s.shares[i]), color(s)]);
  explore(box, {
    name: 'Versions each day', days: days.length,
    index: at => Math.round((at - box.getBoundingClientRect().left) / w * last),
    describe: i => `${story.shortDay(days[i])}: ` + (totals[i] ? rows(i).map(r => r[0] + ' ' + r[1]).join(', ') : 'no reports'),
    show: (i, event) => {
      if (!event) return;
      const at = box.getBoundingClientRect();
      line.setAttribute('x1', x(i)); line.setAttribute('x2', x(i)); line.setAttribute('visibility', 'visible');
      showTip(event.clientX ?? at.left + x(i), event.clientY ?? at.top + 40, story.shortDay(days[i]), rows(i));
    },
    leave: () => { line.setAttribute('visibility', 'hidden'); hideTip(); },
  });
}

function table({head, rows}) {
  // A long source path wraps at its slashes.
  const cell = (tag, text) => { const c = html(tag); text.split(/([^/]*\/)/).filter(Boolean).forEach((part, i) => c.append(...i ? [html('wbr'), part] : [part])); return c; };
  const t = html('table'), line = (cells, tag) => { const r = html('tr'); r.append(...cells.map(c => cell(tag, String(c)))); return r; };
  const top = html('thead'), body = html('tbody');
  top.append(line(head, 'th'));
  body.append(...rows.map(r => line(r, 'td')));
  t.append(top, body);
  return t;
}

// Fills a section, or hides it while there is nothing to say.
function section(id, content, fill) {
  $(id).hidden = !content;
  if (!content) return;
  $(id).querySelector('h2').textContent = content.title;
  fill(content);
}

function render() {
  hideTip();
  origins();
  today();
  sea(!level);
  section('desktop', story.desktop(data), d => { bars($('widgets'), d.widgets); bars($('styles'), d.styles); bars($('extras'), d.extras); });
  section('updates', story.updates(data), u => {
    $('adoption').textContent = u.adoption;
    $('downloads').textContent = u.downloads;
    $('notes').href = 'https://github.com/profilaz3/halcyon/releases/tag/v' + encodeURIComponent(u.latest.version);
    $('releases').replaceChildren(...u.releases.map(r => {
      const row = html('li');
      row.append(html('b', r.version), html('span', story.shortDay(r.date)), html('b', r.days === null ? 'Not yet' : r.days ? story.plural(r.days, 'day') : 'Same day'));
      return row;
    }));
    versionChart();
  });
  section('staying', story.staying(data), s => $('weeks').replaceChildren(...s.points.slice(0, 9).map(p => {
    const column = html('div'), bar = html('i');
    bar.style.setProperty('--share', p.share * 100 + '%');
    column.append(bar, html('b', story.percent(p.share)), html('span', p.week ? 'Week ' + p.week : 'Start'));
    column.onpointermove = e => showTip(e.clientX, e.clientY, p.week ? 'After ' + story.plural(p.week, 'week') : 'First seen', [['Computers', `${story.count(p.stayed)} of ${story.count(p.of)}`]]);
    column.onpointerleave = hideTip;
    return column;
  })));
  section('places', story.places(data), p => { bars($('countries'), p.top); $('one-each').textContent = p.one.length ? `One computer each in ${story.list(p.one)}.` : ''; });
  section('computers', story.computers(data), c => $('systems').replaceChildren(...c.groups.map(([name, rows]) => {
    const group = html('div'), list = html('ul', undefined, 'bars');
    bars(list, rows);
    group.append(html('h3', name), list);
    return group;
  })));
  section('problems', story.problems(data), p => {
    bars($('problem-list'), p.items);
    $('crashes').replaceChildren(p.crashes.length ? table({head: ['Where', 'Part', 'Version', 'Reports'], rows: p.crashes.slice(0, 8).map(story.crashRow)})
      : html('div', 'Nobody has sent one in the last four weeks.'));
  });
  const tables = story.tables(data), select = $('table'), chosen = select.value;
  select.replaceChildren(...tables.map(t => html('option', t.name)));
  if (tables.some(t => t.name === chosen)) select.value = chosen;
  select.onchange = () => {
    const t = tables[select.selectedIndex];
    $('table-note').textContent = t.note;
    $('table-body').replaceChildren(table(t));
    $('table-body').scrollTop = 0;
  };
  select.onchange();
  const at = new Date(data.generated_at).toLocaleString('en-GB', {day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit', timeZone: 'UTC'});
  $('updated').textContent = `Counted from Halcyon ${data.since_version} on, and updated every hour. Last update: ${at} UTC. Days follow UTC too.`;
}

function status(text) {
  $('status').textContent = text;
  $('status').hidden = !text;
}

async function load() {
  // Without a limit, a request that never ends would block every later one.
  const response = await fetch('/api/summary.json', {headers: {Accept: 'application/json'}, signal: AbortSignal.timeout(20_000)});
  if (response.status === 503) return null;
  if (!response.ok) throw Error('The summary answered ' + response.status);
  return response.json();
}

// `drawn` names what is on screen. It is set only once everything is drawn.
let loading = false, drawn = '';
async function refresh() {
  if (loading || drawn && document.hidden) return;
  loading = true;
  try {
    const summary = await load();
    if (!summary) return missing('The first numbers are being counted. Check back within the hour.');
    // A page left open past midnight needs new words for the same numbers.
    const version = summary.generated_at + ' ' + story.utcDay();
    if (drawn !== version) {
      data = summary;
      $('content').hidden = false;
      render();
      if (!drawn && location.hash.length > 1) $(location.hash.slice(1))?.scrollIntoView();
      drawn = version;
    }
    status(story.late(data) ? 'The hourly update is late. These are the last numbers we have.' : '');
  } catch (error) {
    console.error(error);
    missing('The numbers didn’t load. Try again in a minute.');
  } finally {
    loading = false;
  }
}
function missing(why) {
  if (drawn) return status('Couldn’t update just now. These are the last numbers we have.');
  $('content').hidden = true;
  $('number').textContent = '\u00a0';
  $('line').textContent = why;
}
const redraw = () => { if (drawn) render(); };
let resized;
addEventListener('resize', () => { clearTimeout(resized); resized = setTimeout(redraw, 120); });
document.addEventListener('visibilitychange', refresh);
setInterval(refresh, 5 * 60 * 1000);
// Labels are placed by their width, so they move when the font arrives.
document.fonts.addEventListener('loadingdone', redraw);
refresh();
