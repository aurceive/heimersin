'use strict';
// The fight in detail, under the round timeline: damage over time and bonuses of the round, what deals the damage, and how
// much fights differ. Loaded before base.js and uses its pieces when called.

const GIVE = {hp: 'HP', hpp: 'HP', atk: 'ATK', atkp: 'ATK', def: 'DEF', defp: 'DEF', em: 'EM', er: 'ER', cr: 'CRIT Rate', cd: 'CRIT DMG', dmgp: 'DMG', rb: 'reaction bonus', pyrop: 'Pyro', hydrop: 'Hydro', cryop: 'Cryo', electrop: 'Electro', anemop: 'Anemo', geop: 'Geo', dendrop: 'Dendro', phyp: 'Physical'};
const FLAT = ['hp', 'atk', 'def', 'em'];
/** What a bonus gives. Many grow during the fight, so it is a range: `+12–48% CRIT DMG`. */
const gives = r => Object.entries(r).map(([k, [a, b]]) => {
  const f = FLAT.includes(k) ? int : x => String(Math.round(x * 100)), lo = f(a), hi = f(b);
  return `+${lo === hi ? hi : `${lo}–${hi}`}${FLAT.includes(k) ? '' : lang === 'ru' ? '\u00a0%' : '%'} ${T(GIVE[k] || k)}`;
}).join(', ');
const bonusName = b => (lang === 'ru' ? b.name : b.en) || b.id;

let deep = false; // the round's damage and bonuses are shown
const opened = new Set(), whole = new Set(); // open sections, lists shown in full

/** Rows for the timeline, as long as the fight, `end`. Which bonuses are named and their shares are of the round `i` at `from`, `len` long; all in frames. */
function roundRows(m, d, i, from, len, end) {
  const R = d.ribbon, keys = m.characters.map(x => x.key), pc = f => Math.max(0, Math.min(100, f / end * 100)), sec = f => point((f / 60).toFixed(1)), N = 360;
  const bins = Array.from({length: N}, () => ({}));
  for (const [f, c, , v] of R.hits) if (f < end) { const b = bins[Math.floor(f / end * N)], k = R.chars[c]; b[k] = (b[k] || 0) + v; }
  const top = Math.max(1, ...bins.map(b => Object.values(b).reduce((x, y) => x + y, 0)));
  const bars = bins.map((b, n) => h('div', {title: [`${sec(n * end / N)}–${sec((n + 1) * end / N)} ${T('s')}`, ...keys.filter(k => b[k]).map(k => `${character(k).name}: ${int(b[k])}`)].join('\n')}, keys.filter(k => b[k]).map(k => h('i', {style: `${tint(k, keys)};height:${b[k] / top * 100}%`}))));
  const all = R.buffs.map(b => ({...b, share: b.by[i]})).filter(b => b.share > .02).sort((a, b) => b.share - a.share);
  // a bar as wide as the round says nothing, so only bonuses that come and go get one
  const steady = b => b.spans.some(([a, z]) => a <= from + 60 && z >= from + len - 120), timed = all.filter(b => !steady(b)), rest = all.filter(steady), list = whole.has('bonus') ? timed : timed.slice(0, 10);
  const name = b => [h('span', {title: b.id}, h('b', {}, bonusName(b)), ' ', h('span', {class: 'dim small'}, gives(b.range))), h('em', {class: 'num'}, pct(b.share))];
  const row = b => h('div', {class: 'lane bonus'}, h('span', {class: 'name'}, name(b)),
    h('div', {class: 'track'}, b.spans.filter(([a]) => a < end).map(([a, z]) => h('i', {style: `left:${pc(a)}%;width:${Math.max(.15, pc(z) - pc(a))}%`, title: `${sec(a)}–${sec(Math.min(z, end))} ${T('s')}`}))));
  return {
    rows: [h('div', {class: 'lane'}, h('span', {class: 'name plain'}, h('b', {}, T('Damage over time'))), h('div', {class: 'track damage', role: 'img', 'aria-label': T('Damage over time')}, bars, stretch(m, R, end))), energyRows(m, d, end), list.map(row)],
    after: [timed.length > 10 && h('div', {}, h('button', {'data-keep': 'bonus', onclick: () => { toggle(whole, 'bonus'); }}, whole.has('bonus') ? T('Show fewer') : T('Show all bonuses: {0}', timed.length))),
      h('p', {class: 'dim small'}, T('A bar shows when the bonus acts on whoever is hitting; the number is the share of the round\'s damage it boosts.')),
      rest.length > 0 && h('div', {}, h('h3', {}, T('Active the whole round')), h('div', {class: 'steady'}, rest.map(b => h('div', {}, name(b)))))],
  };
}
/** The energy of those who burst in this fight: a filled line up to the cost of the burst, and what they had when they burst. */
function energyRows(m, d, end) {
  const keys = m.characters.map(x => x.key), pc = f => f / end * 100, sec = f => point((f / 60).toFixed(1));
  return keys.filter(k => d.energy?.[k]?.bursts.length).map(k => {
    const {max, steps, bursts} = d.energy[k], inside = steps.filter(s => s[0] > 0 && s[0] < end), y = e => 100 - e / max * 100;
    let now = steps[0][1], path = `M0 100V${y(now)}`;
    for (const [f, e] of inside) { path += `H${pc(f)}V${y(e)}`; now = e; }
    const line = document.createElementNS(SVG, 'svg'), shape = document.createElementNS(SVG, 'path'), used = bursts.filter(([f]) => f < end);
    for (const [a, v] of Object.entries({viewBox: '0 0 100 100', preserveAspectRatio: 'none', 'aria-hidden': 'true'})) line.setAttribute(a, v);
    shape.setAttribute('d', path + 'H100V100Z');
    line.append(shape);
    const tell = T('Energy of {0}: {1} at the start of the fight, {2} at the end, {3} to burst', character(k).name, Math.round(steps[0][1]), Math.round(now), int(max));
    return h('div', {class: 'lane energy', style: tint(k, keys)}, h('span', {class: 'name'}, face(k, 'round'), h('span', {class: 'told'}, T('energy'), ' ', h('b', {class: 'num'}, int(max)))),
      h('div', {class: 'track', role: 'img', 'aria-label': tell, title: tell}, line, used.map(([f, e]) => h('i', {class: 'cast', style: `left:${pc(f)}%`, title: `Q, ${sec(f)} ${T('s')}: ${Math.round(e)}/${int(max)}`}))));
  });
}
/** Drag over the damage to see what is dealt in that stretch and by whom. */
function stretch(m, R, end) {
  const mark = h('i', {class: 'stretch', hidden: true}), note = h('span', {class: 'stretch-note num', role: 'status', hidden: true}), box = h('div', {class: 'stretch-area', title: T('Drag to see the damage of a stretch')}, mark, note);
  let a = null;
  const where = e => { const r = box.getBoundingClientRect(); return Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)); };
  const show = b => {
    const [x, y] = [Math.min(a, b), Math.max(a, b)], f = x * end, t = y * end, by = {};
    if (t - f < 6) return;
    for (const [n, c, , v] of R.hits) if (n >= f && n < t) by[R.chars[c]] = (by[R.chars[c]] || 0) + v;
    const sum = Object.values(by).reduce((p, q) => p + q, 0), s = (t - f) / 60;
    mark.hidden = note.hidden = false;
    mark.style = `left:${x * 100}%;width:${(y - x) * 100}%`;
    // beside the stretch, on the side with more room in view
    const view = box.closest('.fight-scroll')?.getBoundingClientRect(), own = box.getBoundingClientRect(), right = !view || own.left + own.width * (x + y) / 2 < (view.left + view.right) / 2;
    note.style = right ? `left:${y * 100}%` : `right:${(1 - x) * 100}%`;
    note.replaceChildren(h('b', {}, `${int(sum / s)} DPS`), ` · ${point(s.toFixed(1))} ${T('s')} · ${int(sum)}`, ...m.characters.filter(z => by[z.key]).map(z => h('span', {}, face(z.key, 'round'), pct(by[z.key] / sum))));
  };
  box.addEventListener('pointerdown', e => { a = where(e); mark.hidden = note.hidden = true; box.setPointerCapture(e.pointerId); e.preventDefault(); });
  box.addEventListener('pointermove', e => { if (a !== null && box.hasPointerCapture(e.pointerId)) show(where(e)); });
  box.addEventListener('pointerup', () => { a = null; });
  return box;
}
/** Every hit of the shown fight as a table for a spreadsheet. */
function hitsTable(m, d) {
  const R = d.ribbon, cell = x => `"${String(x).replaceAll('"', '""')}"`;
  saveFile(new Blob(['\ufeff' + [['Second', 'Round', 'Character', 'Hit', 'Damage'].map(x => T(x)), ...R.hits.map(([f, c, a, v]) => [(f / 60).toFixed(2), d.closed.filter(x => x <= f).length + 1, character(R.chars[c]).name, R.abils[a], Math.round(v)])].map(r => r.map(cell).join(',')).join('\r\n')], {type: 'text/csv'}), character(m.characters[0].key).en.replace(/[^\w]+/g, '-') + '-hits.csv');
}
const toggle = (set, k) => { if (set.has(k)) set.delete(k); else set.add(k); };

/** Everything about the whole fight; `each` gives the DPS of every fight and is asked for only when needed. */
/** One source of damage as a bar; the longest is `top`. */
const hitBar = (top, keys) => x => h('div', {class: 'hit', style: tint(x.char, keys)}, face(x.char, 'round'), h('span', {}, x.abil, h('span', {class: 'dim small'}, ` ×${point(x.count.toFixed(x.count % 1 ? 1 : 0))}`)), h('b', {class: 'num'}, pct(x.share)), h('u', {}, h('i', {style: `width:${x.share / top * 100}%`})));
function fightSections(m, d, each) {
  const keys = m.characters.map(x => x.key), hits = d.hits.filter(x => x.share >= .001);
  const section = (key, name, fill) => {
    const box = h('div', {class: 'stack'}), draw = () => box.replaceChildren(...[fill(draw)].flat(9).filter(Boolean));
    const e = h('details', {open: opened.has(key), ontoggle: () => { if (e.open) { opened.add(key); if (!box.childNodes.length) draw(); } else opened.delete(key); }}, h('summary', {}, name), box);
    if (opened.has(key)) draw();
    return e;
  };
  const bar = hitBar(hits[0]?.share, keys);
  return h('div', {class: 'stack sections'},
    section('hits', T('What deals the damage'), draw => [h('div', {class: 'hits'}, (whole.has('hits') ? hits : hits.slice(0, 12)).map(bar)), hits.length > 12 && h('div', {}, h('button', {onclick: () => { toggle(whole, 'hits'); draw(); }}, whole.has('hits') ? T('Show fewer') : T('Show all: {0}', hits.length))), h('p', {class: 'dim small'}, T('Hit names come from gcsim. The number after a name is how many hits a fight has on average.')), d.ribbon && h('div', {}, act('download', T('All hits as a table (CSV)'), () => hitsTable(m, d)))]),
    section('spread', T('How much fights differ'), () => {
      const box = h('div', {}, empty(T('Calculating…')));
      each().then(v => box.replaceChildren(histogram(v))).catch(e => box.replaceChildren(empty(e.message)));
      return box;
    }));
}
function histogram(v) {
  const N = 24, a = Math.min(...v), b = Math.max(...v), w = (b - a) / N || 1, n = Array(N).fill(0);
  for (const x of v) n[Math.min(N - 1, Math.floor((x - a) / w))]++;
  const top = Math.max(...n);
  return h('div', {class: 'stack'}, h('div', {class: 'histogram', role: 'img', 'aria-label': T('DPS from {0} to {1}', int(a), int(b))}, n.map((k, i) => h('i', {title: `${int(a + i * w)}–${int(a + (i + 1) * w)} DPS: ${many(k, 'fight', 'fights')}`, style: `height:${k / top * 100}%`}))),
    h('div', {class: 'row spread num small dim'}, h('span', {}, int(a)), h('span', {}, int(b))), h('p', {class: 'dim small'}, T('DPS in {0} fights with random energy and delays. The taller the bar, the more fights ended there.', v.length)));
}
