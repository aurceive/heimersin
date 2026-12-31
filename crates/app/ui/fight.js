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
/** What a bonus of the fight gives, also when it never got to give it. */
const gaveOf = b => gives(b.range) || T('amount unknown: its condition was not met');
const bonusName = b => (lang === 'ru' ? b.name : b.en) || b.id;

/** The name of a hit: gcsim's, except for reactions and normal attacks, which it counts from 0. */
const hitName = s => REACTIONS[s] ? T(REACTIONS[s]) : /^Normal \d$/.test(s) ? T('Normal attack {0}', +s.at(-1) + 1) : s;

const folds = {enemy: false, bonus: false}; // which folds under the lanes are open
const opened = new Set(), whole = new Set(); // open sections, lists shown in full

/** What some rounds had of a bonus, in short: the share of their damage it made bigger, or why there is none. `under` counts the hits under it. */
const useOf = (share, under) => share ? pct(share) : T(under ? 'of no use to these hits' : 'no hits under it');
/** The bars of a bonus or an element over a fight `end` frames long. A bonus that changes grows taller with it. */
function spanBars(spans, grows, end, more) {
  const pc = (f, a = 0, z = end) => +((f - a) / (z - a) * 100).toFixed(2), sec = f => point((f / 60).toFixed(1));
  return spans.filter(([a]) => a < end).map(([a, last]) => {
    const z = Math.min(end, last + 1), first = grows.findLast(x => x[0] <= a) || grows[0], steps = first && [[a, first[1]], ...grows.filter(x => x[0] > a && x[0] < z)];
    // the top edge as steps; even the smallest amount can be seen
    const top = steps?.flatMap(([f, part], n) => [f, steps[n + 1]?.[0] ?? z].map(x => `${pc(x, a, z)}% ${Math.round((1 - part) * 80)}%`));
    return h('i', {...more, style: `left:${pc(a)}%;width:${Math.max(.15, pc(z - a))}%` + (top ? `;clip-path:polygon(0% 100%,${top.join(',')},100% 100%)` : ''), title: `${sec(a)}–${sec(z)} ${T('s')}`});
  });
}
/** Rows of bonuses for the timeline, as long as the fight, `end`, by who gives them in the order of `keys`. Which are named and what they gave are of the rounds in view:
 * from the frame `from`, `len` long; `dealt` is the damage of each round, 0 for those out of view. `choose(n)` is called when the bonus of this place in the list is pressed. */
function bonusRows(d, dealt, from, len, end, keys, choose) {
  const total = dealt.reduce((a, x) => a + x, 0), over = v => dealt.reduce((n, x, i) => n + (x && v(i)), 0);
  const all = d.ribbon.buffs.map((b, n) => ({...b, n, share: total && over(i => b.by[i] * dealt[i]) / total, hits: over(i => b.under[i])})).filter(b => b.spans.some(([a, z]) => a < from + len && z >= from)).sort((a, b) => b.share - a.share || b.hits - a.hits);
  // one that neither changes nor ends says less, so its bar is thin
  const steady = b => !b.grows.some(x => x[0] > from && x[0] < from + len) && b.spans.some(([a, z]) => a <= from + 60 && z >= from + len - 120);
  const title = b => `${bonusName(b)} ${gaveOf(b)}`;
  const row = (b, v) => {
    const same = v.filter(x => title(x) === title(b)); // some kits split a bonus in parts that look alike
    return h('div', {class: `lane bonus${steady(b) ? ' steady' : ''}${b.share ? '' : ' idle'}`, style: b.from ? tint(b.from, keys) : ''},
      h('span', {class: 'name'}, h('button', {type: 'button', class: 'bonus-name', 'data-bonus': b.n, onclick: () => choose(b.n)}, h('span', {}, h('b', {}, bonusName(b), same.length > 1 && ` · ${same.indexOf(b) + 1}`), ' ', h('span', {class: 'dim small'}, gaveOf(b)))), h('em', {class: b.share ? 'num' : 'dim nil'}, Object.keys(b.range).length ? useOf(b.share, b.hits) : '')),
      h('div', {class: 'track'}, spanBars(b.spans, b.grows, end, {onclick: () => choose(b.n)})));
  };
  return {
    count: all.length,
    rows: [...keys, null].map(who => [who, all.filter(b => b.from === who)]).filter(x => x[1].length).flatMap(([who, v]) => [
      h('div', {class: 'giver'}, h('span', {}, who ? face(who, 'round') : icon('team', 'round'), h('b', {}, who ? character(who).name : T('The whole team')), h('span', {class: 'dim num'}, String(v.length)))), v.map(b => row(b, v))]),
    after: [h('p', {class: 'dim small'}, T('A bar shows when the bonus acts and is taller while it gives more; a thin one does not change for the whole round. The number is the share of the damage in view it boosts.'))],
  };
}
/** The elements on the enemy and the reactions, one row each, for the time in view from `from`, `len` long. `choose(f, name)` is called when a reaction is pressed. */
function enemyRows(d, from, len, end, choose) {
  const {elements, reactions} = d.ribbon.enemy, pc = f => f / end * 100, inRound = f => f >= from && f < from + len;
  const lasts = x => x.spans.reduce((n, [a, z]) => n + Math.max(0, Math.min(z + 1, from + len) - Math.max(a, from)), 0) / len;
  const row = (name, color, what, marks, more) => h('div', {class: 'lane bonus', style: `--c:var(--${color})`}, h('span', {class: 'name'}, h('b', {}, name), h('em', {class: 'num'}, what)), h('div', {class: 'track', ...more}, marks));
  const on = elements.filter(x => x.id !== 'dendro-fuel' && lasts(x) > 0).sort((a, b) => lasts(b) - lasts(a)), kinds = new Map();
  for (const [f, id] of reactions) if (f < end) { const k = T(REACTIONS[id] || id); if (!kinds.has(k)) kinds.set(k, []); if (!kinds.get(k).some(x => x[0] === f)) kinds.get(k).push([f, id]); }
  const count = v => v.filter(x => inRound(x[0])).length, met = [...kinds].filter(x => count(x[1])).sort((a, b) => count(b[1]) - count(a[1]));
  const COLOR = {frozen: 'cryo', quicken: 'dendro', burning: 'pyro'};
  return {
    elements: on.map(x => T(ELEMENT[x.id] || REACTIONS[x.id] || x.id)), count: met.reduce((n, x) => n + count(x[1]), 0),
    rows: [...on.map(x => row(T(ELEMENT[x.id] || REACTIONS[x.id] || x.id), COLOR[x.id] || x.id, pct(lasts(x)), spanBars(x.spans, [], end))),
      ...met.map(([k, v]) => row(k, 'dim', '×' + count(v), v.map(([f]) => h('u', {style: `left:${pc(f)}%`, title: `${k}, ${point((f / 60).toFixed(1))} ${T('s')}`})), {onclick: e => {
        // a mark is thin: take the nearest
        const r = e.currentTarget.getBoundingClientRect(), at = x => Math.abs(r.left + x[0] / end * r.width - e.clientX), near = v.reduce((a, x) => at(x) < at(a) ? x : a);
        if (at(near) < 12) choose(...near);
      }}))],
    after: [h('p', {class: 'dim small'}, T('The percent is how much of the time in view the element is on the enemy; how strong it is there is not shown. A mark is one reaction.'))],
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
