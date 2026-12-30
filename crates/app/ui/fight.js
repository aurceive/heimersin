'use strict';
// The fight in detail, under its timeline: the bonuses, what deals the damage, and how
// much fights differ. Loaded before base.js and uses its pieces when called.

const GIVE = {hp: 'HP', hpp: 'HP', atk: 'ATK', atkp: 'ATK', def: 'DEF', defp: 'DEF', em: 'EM', er: 'ER', cr: 'CRIT Rate', cd: 'CRIT DMG', dmgp: 'DMG', rb: 'reaction bonus', pyrop: 'Pyro', hydrop: 'Hydro', cryop: 'Cryo', electrop: 'Electro', anemop: 'Anemo', geop: 'Geo', dendrop: 'Dendro', phyp: 'Physical'};
const FLAT = ['hp', 'atk', 'def', 'em'];
/** What a bonus gives. Many grow during the fight, so it is a range: `+12–48% CRIT DMG`. */
const gives = r => Object.entries(r).map(([k, [a, b]]) => {
  const f = FLAT.includes(k) ? int : x => String(Math.round(x * 100)), lower = k === 'edef' || k.startsWith('res-'), lo = f(Math.abs(a)), hi = f(Math.abs(b));
  const what = k === 'edef' ? T('DEF of the enemy') : lower ? T('{0} RES of the enemy', T(ELEMENT[k.slice(4)] || 'Physical')) : T(GIVE[k] || k);
  return `${lower === b < 0 ? '+' : '−'}${lo === hi ? hi : `${lo}–${hi}`}${FLAT.includes(k) ? '' : lang === 'ru' ? '\u00a0%' : '%'} ${what}`;
}).join(', ');
const bonusName = b => (lang === 'ru' ? b.name : b.en) || b.id;

/** The name of a hit: gcsim's, except for reactions and normal attacks, which it counts from 0. */
const hitName = s => REACTIONS[s] ? T(REACTIONS[s]) : /^Normal \d$/.test(s) ? T('Normal attack {0}', +s.at(-1) + 1) : s;

let deep = false; // the bonuses are shown
const opened = new Set(), whole = new Set(); // open sections, lists shown in full

/** Rows of bonuses for the timeline, as long as the fight, `end`. Which bonuses are named and their shares are of the round `i` at `from`, `len` long; all in frames.
 * `choose(n)` is called when the bonus of this place in the list is pressed. */
function bonusRows(d, i, from, len, end, choose) {
  const R = d.ribbon, pc = f => Math.max(0, Math.min(100, f / end * 100)), sec = f => point((f / 60).toFixed(1));
  const all = R.buffs.map((b, n) => ({...b, n, share: b.by[i]})).filter(b => b.share > .02).sort((a, b) => b.share - a.share);
  // a bar as wide as the round says nothing, so only bonuses that come and go get one
  const steady = b => b.spans.some(([a, z]) => a <= from + 60 && z >= from + len - 120), timed = all.filter(b => !steady(b)), rest = all.filter(steady), list = whole.has('bonus') ? timed : timed.slice(0, 10);
  const name = b => [h('button', {type: 'button', class: 'bonus-name', 'data-bonus': b.n, title: b.id, onclick: () => choose(b.n)}, h('span', {}, h('b', {}, bonusName(b)), ' ', h('span', {class: 'dim small'}, gives(b.range)))), h('em', {class: 'num'}, pct(b.share))];
  const row = b => h('div', {class: 'lane bonus'}, h('span', {class: 'name'}, name(b)),
    h('div', {class: 'track'}, b.spans.filter(([a]) => a < end).map(([a, z]) => h('i', {onclick: () => choose(b.n), style: `left:${pc(a)}%;width:${Math.max(.15, pc(z) - pc(a))}%`, title: `${sec(a)}–${sec(Math.min(z, end))} ${T('s')}`}))));
  return {
    count: all.length,
    rows: list.map(row),
    after: [timed.length > 10 && h('div', {}, h('button', {'data-keep': 'bonus', onclick: () => { toggle(whole, 'bonus'); }}, whole.has('bonus') ? T('Show fewer') : T('Show all bonuses: {0}', timed.length))),
      h('p', {class: 'dim small'}, T('A bar shows when the bonus acts on whoever is hitting; the number is the share of the round\'s damage it boosts.')),
      rest.length > 0 && h('div', {}, h('h3', {}, T('Active the whole round')), h('div', {class: 'steady'}, rest.map(b => h('div', {}, name(b)))))],
  };
}
/** Every hit of the shown fight as a table for a spreadsheet. */
function hitsTable(m, d) {
  const R = d.ribbon, cell = x => `"${String(x).replaceAll('"', '""')}"`;
  saveFile(new Blob(['\ufeff' + [['Second', 'Round', 'Character', 'Hit', 'Damage'].map(x => T(x)), ...R.hits.map(([f, c, a, v]) => [(f / 60).toFixed(2), d.closed.filter(x => x <= f).length + 1, character(R.chars[c]).name, R.abils[a], Math.round(v)])].map(r => r.map(cell).join(',')).join('\r\n')], {type: 'text/csv'}), character(m.characters[0].key).en.replace(/[^\w]+/g, '-') + '-hits.csv');
}
const toggle = (set, k) => { if (set.has(k)) set.delete(k); else set.add(k); };

/** Everything about the whole fight; `each` gives the DPS of every fight and is asked for only when needed. */
/** One source of damage as a bar; the longest is `top`. */
const hitBar = (top, keys) => x => h('div', {class: 'hit', style: tint(x.char, keys)}, face(x.char, 'round'), h('span', {}, hitName(x.abil), h('span', {class: 'dim small'}, ` ×${point(x.count.toFixed(x.count % 1 ? 1 : 0))}`)), h('b', {class: 'num'}, pct(x.share)), h('u', {}, h('i', {style: `width:${x.share / top * 100}%`})));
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
