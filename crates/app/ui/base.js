'use strict';
// The rotation base and the user's own teams (docs/pages.md). Shared data is the Base section, own data is My teams.

const $ = id => document.getElementById(id);
/** An element: `h('p', {class: 'dim'}, 'text', node)`. Text is always inserted as text. */
function h(tag, attrs, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v === false || v == null) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'value') e.value = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  e.append(...kids.flat(9).filter(x => x != null && x !== false));
  return e;
}
const int = x => Math.round(x).toLocaleString(lang === 'ru' ? 'ru-RU' : 'en-US');
const point = s => lang === 'ru' ? s.replace('.', ',') : s;
const pct = x => point((x * 100).toFixed(1)).replace('-', '−') + (lang === 'ru' ? '\u00a0%' : '%');

/** The site without a server (docs/site.md): `site.js` answers instead, and there is no search. */
const site = typeof answer === 'function';
async function call(path, body) {
  if (site) try { return await answer(path, body); } catch (e) { throw new Error(T(e.message)); }
  let r;
  try {
    r = await fetch(path, body === undefined ? {} : {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body)});
  } catch {
    throw new Error(T('The server is not responding. Start it with the heimersin command and reload the page.'));
  }
  const v = await r.json();
  if (!r.ok) throw new Error(T(v.error || 'Server error'));
  return v;
}
let tipTimer;
function say(text) {
  $('tip').textContent = text;
  $('tip').hidden = false;
  clearTimeout(tipTimer);
  tipTimer = setTimeout(() => { $('tip').hidden = true; }, 4500);
}
const guard = f => async (...a) => { try { return await f(...a); } catch (e) { say(e.message); } };

// ---------------------------------------------------------------------------------------------
// Data

let meta, squads, own = [], loaded = {};
/** Names follow the language; both stay available for search. */
function nameAll() {
  for (const x of [everyone, pick, arms, suits].flatMap(Object.values)) { x.ru ??= x.name; x.name = lang === 'ru' ? x.ru : x.en || x.ru; }
}
const inSquad = k => k.replace(/^(aether|lumine)(?=.)/, 'traveler');
const squadId = keys => keys.map(inSquad).sort().join('-');
/** `pick` is what the simulator supports; `everyone`, `arms` and `suits` are all characters, weapons and sets. */
const everyone = {}, pick = {}, arms = {}, suits = {};
const hero = k => everyone[inSquad(k)] || {key: k, name: k, element: ''};
/** Which twin it is: this matters for gear. */
const twin = k => (k.startsWith('lumine') ? ` (${T('Lumine')})` : k.startsWith('aether') ? ` (${T('Aether')})` : '');
/** Who made or calculated it: the names stored in the data are Russian. */
const author = a => a === 'Пронойя' ? T('Pronoia') : a === 'вы' || a === 'you' ? T('you') : a;
const weapon = k => pick[k] || {name: k, class: ''};
const setName = k => pick[k]?.name || k;
const team = keys => keys.map(k => hero(k).name).join(', ');
/** The result of a calculation. A rotation that cannot be played is a valid answer too. */
const plays = c => 2 * c.whole >= c.rolls;
const dps = c => !c ? '—' : plays(c) ? int(c.mean) : T('unplayable');
const levelKey = l => Object.entries(l || {}).sort().map(([k, c]) => `${k}:${c}`).join(',');
const levelName = l => l ? l.split(',').map(x => { const [k, c] = x.split(':'); return T('{0} C{1} instead of C{2}', hero(k).name, c, hero(k).cons); }).join(', ') : T('Baseline');

async function squad(id) {
  return loaded[id] ||= await call('/api/squad?id=' + encodeURIComponent(id));
}
/** The team's number in lists: the baseline if it has been calculated. */
function peak(s) {
  const usual = s.best.filter(b => b.energy === 'usual');
  return usual.find(b => !levelKey(b.level)) || usual[0] || s.best[0];
}

// ---------------------------------------------------------------------------------------------
// Addresses: #squads, #squad/<team>/<tab>?r=<rotation>&e=<energy>&l=<level>, #heroes, #own, #own/<team>/<variant>

const at = () => { const [p, q] = decodeURIComponent(location.hash.slice(1)).split('?'); return {path: p.split('/'), q: new URLSearchParams(q || '')}; };
function link(path, q = {}) {
  const u = new URLSearchParams(at().q);
  for (const [k, v] of Object.entries(q)) { if (v == null || v === '' || v === false) u.delete(k); else u.set(k, v === true ? '1' : v); }
  const s = u.toString();
  return '#' + path + (s ? '?' + s : '');
}
const go = u => { location.hash = u.slice(1); };
const here = q => link(at().path.join('/'), q);

// ---------------------------------------------------------------------------------------------
// Shared pieces

/** A character's color is the element's; a second one of the same element is paler, to tell them apart. */
function tint(k, team) {
  const e = hero(k).element, keys = (team || []).map(inSquad), i = keys.slice(0, Math.max(0, keys.indexOf(inSquad(k)))).filter(x => hero(x).element === e).length;
  return `--c:${i ? `color-mix(in oklab,var(--${e}),var(--ink) ${i * 38}%)` : `var(--${e || 'dim'})`};--g:var(--${e || 'dim'}-g)`;
}
/** Twins share one picture across all elements; the Traveler with no twin named gets Lumine's. */
const twinKey = k => k.replace(/^(aether|lumine).+/, '$1').replace(/^traveler.*/, 'lumine');
/** A picture from `ui/img`, if there is one. They all come from the game. */
const picture = (group, key) => meta.img?.[group]?.includes(key) && h('img', {src: `/img/${group}/${key}.webp`, alt: '', loading: 'lazy'});
const face = (k, cls = '', ...more) => h('span', {class: 'face ' + cls, style: tint(k), 'aria-hidden': 'true'}, picture('heroes', twinKey(k)) || h('b', {}, hero(k).name.slice(0, cls === 'round' ? 2 : 1)), more);
const arm = k => picture('weapons', k) && h('span', {class: 'arm', 'aria-hidden': 'true'}, picture('weapons', k));
const kv = rows => h('dl', {class: 'kv'}, rows.map(([a, b]) => [h('dt', {}, a), h('dd', {}, b)]));
const empty = (...x) => h('p', {class: 'dim'}, ...x);
const ELEMENT = {pyro: 'Pyro', hydro: 'Hydro', electro: 'Electro', cryo: 'Cryo', anemo: 'Anemo', geo: 'Geo', dendro: 'Dendro'};
/** Large portraits; `cons` and `weapon` are shown if known. */
const four = heroes => h('span', {class: 'four'}, heroes.map(x => h('span', {class: 'mem', style: tint(x.key, heroes.map(y => y.key))},
  face(x.key, '', x.cons != null && h('span', {class: 'cons'}, T('C{0}', x.cons))), h('strong', {}, hero(x.key).name), x.weapon && h('span', {class: 'dim small'}, weapon(x.weapon).name))));
/** Search field and elements; `draw(fits)` redraws the list. Matching is by word starts, in both languages. */
function finder(placeholder, draw) {
  const run = () => {
    const w = input.value.toLowerCase().split(/[\s,]+/).filter(Boolean);
    draw(keys => w.every(x => keys.some(k => `${hero(k).name} ${hero(k).ru} ${hero(k).en}`.toLowerCase().split(/[\s(]+/).some(n => n.startsWith(x)))) && (!pickEl || keys.some(k => hero(k).element === pickEl)), !!w.length || !!pickEl);
  };
  let pickEl = '';
  const input = h('input', {type: 'search', placeholder, 'aria-label': placeholder, oninput: run});
  const els = Object.entries(ELEMENT).map(([k, n]) => h('button', {class: 'elem', 'data-el': k, style: `--c:var(--${k})`, 'aria-pressed': 'false', onclick: () => { pickEl = pickEl === k ? '' : k; for (const b of els) b.setAttribute('aria-pressed', String(b.dataset.el === pickEl)); run(); }}, T(n)));
  run();
  return h('div', {class: 'row'}, input, els);
}

/** A round's code, colored by character. */
function circle(c) {
  return c.split(/([a-z_]\w*)/i).map(w => {
    const k = meta.alias[w] || w, e = everyone[inSquad(k)];
    return e && pick[k] ? h('span', {style: `color:var(--${e.element});font-weight:600`}, w) : w;
  });
}

// ---------------------------------------------------------------------------------------------
// Base

const squadCard = (s, b) => h('a', {class: 'card team', href: link('squad/' + s.id, {h: null, q: null, r: null, l: levelKey(b.level)})},
  four(s.heroes.map(key => ({key}))),
  h('span', {class: 'row spread'}, h('span', {}, h('b', {class: 'dps'}, int(b.mean)), h('span', {class: 'dim'}, ' DPS')), h('span', {class: 'dim'}, many(s.rotations, 'rotation', 'rotations'))),
  levelKey(b.level) && h('span', {class: 'dim small'}, levelName(levelKey(b.level))));

function pageSquads() {
  const who = at().q.get('h'), box = h('div', {class: 'groups'});
  const find = finder(T('Names, space-separated'), fits => {
    const list = squads.filter(s => (!who || s.heroes.includes(inSquad(who))) && fits(s.heroes)), full = s => s.heroes.length === 4, usual = s => !levelKey(peak(s).level);
    const group = (name, v) => v.length > 0 && [name && h('h2', {}, name), h('div', {class: 'teams'}, v.map(s => squadCard(s, peak(s))))];
    box.replaceChildren(...[group('', list.filter(s => full(s) && usual(s))), group(T('Other constellations'), list.filter(s => full(s) && !usual(s))), group(T('Incomplete teams'), list.filter(s => !full(s)))].flat().filter(Boolean));
    if (!list.length) box.append(empty(T('The Base has no teams with these characters yet.')));
  });
  return [
    h('div', {class: 'row spread'}, h('h1', {}, T('Team Base')), h('span', {class: 'dim'}, T('Same conditions for every team, baseline constellations'))),
    find,
    who && h('div', {class: 'shared'}, h('span', {}, T('Teams with '), h('b', {}, hero(who).name)), h('a', {class: 'btn', href: link('squads', {h: null})}, T('Show all'))),
    box,
  ];
}

// ---------------------------------------------------------------------------------------------
// Characters

function pageHeroes() {
  const has = {};
  for (const s of squads) for (const k of s.heroes) { const b = has[k] ||= {n: 0, best: 0}; b.n++; b.best = Math.max(b.best, peak(s).mean); }
  const card = x => {
    const c = mineHero(x.key);
    return h('div', {class: 'card person', style: tint(x.key)}, h('a', {href: link('squads', {h: x.key})}, face(x.key), h('span', {}, h('b', {}, x.name), h('span', {class: 'dim small'}, has[x.key] ? T('{0}, up to {1}', many(has[x.key].n, 'team', 'teams'), int(has[x.key].best)) : T('no teams yet')))),
      h('button', {class: c ? 'has' : '', 'aria-label': c ? T('{0}: yours, C{1}', x.name, c.constellation) : T('{0}: mark as yours', x.name), onclick: () => ownHero(x.key)}, c ? T('C{0}', c.constellation) : '+'));
  };
  const all = Object.values(everyone).sort((a, b) => (has[b.key]?.best || 0) - (has[a.key]?.best || 0) || a.name.localeCompare(b.name, lang)), box = h('div', {class: 'people'}), more = h('button', {onclick: () => { every = !every; last(); }});
  let every = false, last;
  const find = finder(T('Name'), (fits, asked) => {
    (last = () => {
      box.replaceChildren(...all.filter(x => fits([x.key]) && (onlyMine ? mineHero(x.key) : asked || every || has[x.key] || mineHero(x.key))).map(card));
      more.textContent = every ? T('Only with teams') : T('Show {0} more', all.filter(x => !has[x.key] && !mineHero(x.key)).length);
      more.hidden = asked || onlyMine;
      if (!box.childNodes.length) box.append(empty(T('Nothing found.')));
    })();
  });
  find.prepend(mineSwitch(() => last()));
  return [h('h1', {}, T('Characters')), mineBar(), find, box, h('div', {}, more)];
}

// ---------------------------------------------------------------------------------------------
// Team

/** What is selected on the team page: conditions, ranked rotations, the current one and its best calculation. */
function view(d) {
  const {q} = at(), energy = q.get('e') === 'none' ? 'none' : 'usual';
  const now = d.calcs.filter(c => c.energy === energy);
  const levels = [...new Set(now.map(c => levelKey(c.level)))].sort((a, b) => a.length - b.length);
  const level = levels.includes(q.get('l') || '') ? q.get('l') || '' : levels[0] ?? '';
  const calcs = now.filter(c => levelKey(c.level) === level).sort((a, b) => b.mean - a.mean);
  const best = r => calcs.find(c => c.rotation === r.id);
  const rows = d.rotations.map(r => ({r, c: best(r)})).sort((a, b) => (b.c?.mean || 0) - (a.c?.mean || 0)).map((x, i) => ({...x, n: i + 1}));
  return {energy, levels, level, calcs, rows, cur: rows.find(x => x.r.id === q.get('r')) || rows[0]};
}

async function pageSquad(id, tab) {
  const s = squads.find(x => x.id === id);
  if (!s) return [h('h1', {}, T('No such team')), h('a', {href: '#squads'}, T('All teams'))];
  const d = await squad(id), v = view(d), saved = own.filter(x => squadId(x.heroes) === id);
  const tabs = [['', T('Team')], ...s.heroes.map(k => [k, hero(k).name, k]), ['calc', T('Calculations')]];
  const now = tabs.some(t => t[0] === tab) ? tab : '';
  const choose = (name, label, list, value) => h('label', {}, label, h('select', {onchange: e => go(here({[name]: e.target.value}))}, list.map(([k, n]) => h('option', {value: k, selected: k === value}, n))));
  return [
    h('div', {class: 'row spread'}, h('div', {class: 'row'}, h('a', {class: 'btn', href: link('squads', {r: null, l: null, e: null}), 'aria-label': T('Back to the Base')}, '←'), h('h1', {}, team(s.heroes)), h('span', {class: 'chip'}, T('Base'))),
      v.cur.c && h('div', {class: 'row'}, !site && h('button', {onclick: () => searchDialog({model: model(v.cur), name: T('{0}, Base No. {1}', hero(v.cur.r.order[0]).name, v.cur.n)})}, T('Find a better rotation')), h('button', {class: 'main', onclick: guard(() => take(v.cur))}, T('Copy to My teams')))),
    h('nav', {class: 'tabs', 'aria-label': T('Team tabs')}, tabs.map(([k, n, who]) => h('a', {class: who && 'who', href: link(`squad/${id}${k && '/' + k}`), 'aria-current': k === now && 'page', 'aria-label': n}, who && face(who, 'round'), h('span', {}, n)))),
    h('div', {class: 'row strip'},
      choose('r', T('Rotation'), v.rows.map(x => [x.r.id, T('No. {0}, {1}', x.n, dps(x.c))]), v.cur.r.id),
      choose('e', T('Energy'), [['', T('normal')], ['none', T('ignored')]], v.energy === 'none' ? 'none' : ''),
      v.levels.length > 1 && choose('l', T('Constellations'), v.levels.map(l => [l, levelName(l)]), v.level)),
    now === '' && saved.length > 0 && h('div', {class: 'shared'}, h('span', {}, T('You have this team: '), h('b', {}, saved.map(x => x.name).join(', '))), h('a', {class: 'btn', href: '#own/' + id}, T('Open mine'))),
    ...(now === '' ? tabTeam(s, v) : now === 'calc' ? tabCalc(s, d, v) : tabHero(s, v, now)),
  ];
}

// --- the round timeline, shared by the Base and My teams

const fights = new Map();
/** A traced fight: who pressed what and dealt how much damage. The server runs it once per variant. */
function fight(m, lag = [0, 10]) {
  const key = JSON.stringify([m, lag]);
  if (!fights.has(key)) {
    const p = call('/api/eval', {items: [m], lag, rolls: 24, detail: true}).then(([x]) => { if (x.error) throw new Error(x.error); return x.detail; });
    p.catch(() => fights.delete(key));
    fights.set(key, p);
  }
  return fights.get(key);
}
const KEYS = {skill: ['E', 'Skill'], burst: ['Q', 'Burst'], attack: ['N', 'Normal attacks'], charge: ['C', 'Charged attack'], dash: ['D', 'Dash'], jump: ['J', 'Jump'], walk: ['W', 'Walk']};
function keyName(e) {
  const p = e.params || {}, [t, n] = (KEYS[e.action] || [e.action, e.action]).map(x => T(x));
  return e.action !== 'skill' ? [t, n] : p.unseal ? [t + p.unseal, T('Skill, seal {0}', p.unseal)] : p.hold ? ['E↓', T('Hold skill')] : [t, n];
}
/** Actions by round: [{len, acts: [{who, t, name, a, b, n}]}]; consecutive attacks form one block. */
function rounds(d) {
  const ends = d.closed.length >= 6 ? d.closed.slice(0, 6) : [...d.closed, d.end], ev = d.line.filter(e => e.swap || e.action && !e.auto);
  return ends.map((to, i) => {
    const from = i ? ends[i - 1] : 0, acts = [];
    ev.forEach((e, j) => {
      if (!e.action || e.action === 'wait' || e.f < from || e.f >= to) return;
      const a = e.f - from, b = Math.min(ev[j + 1]?.f ?? to, to) - from, [t, name] = keyName(e), last = acts.at(-1);
      if (e.action === 'attack' && last?.t === t && last.who === e.char && last.b === a) { last.b = b; last.n++; } else acts.push({who: e.char, t, name, a, b, n: 1, light: ['dash', 'jump', 'walk'].includes(e.action)});
    });
    return {len: to - from, acts};
  });
}
/** Identical consecutive rounds share one button, such as 2–6. */
function sameRounds(circles) {
  const out = [];
  circles.forEach((c, i) => { const l = out.at(-1); if (l && circles[l.from] === c) l.to = i; else out.push({from: i, to: i}); });
  return out;
}
let round = 1;
/** The variant's rotation: a round on the timeline and damage shares. */
function score(m, mean, href, lag) {
  const box = h('div', {class: 'stack', 'aria-busy': 'true'}, h('div', {class: 'wait'}, T('Calculating the round…')));
  fight(m, lag).then(d => box.replaceWith(timeline(m, d, mean, href, () => call('/api/eval', {items: [m], lag: lag || [0, 10], rolls: 300, detail: false}).then(([x]) => { if (x.error) throw new Error(x.error); return x.each; })))).catch(e => { box.removeAttribute('aria-busy'); box.replaceChildren(empty(T('The round was not calculated: {0}', e.message))); });
  return box;
}
/** The same for a fight already played. `href(key)` is where a share leads. */
function timeline(m, d, mean, href, each) {
  const box = h('div', {class: 'stack'}), keys = m.heroes.map(x => x.key), sec = f => point((f / 60).toFixed(1));
  let more; // sections about the whole fight do not change with the round
  const draw = () => {
    const list = rounds(d), same = sameRounds(m.circles).filter(g => g.from < list.length), g = same.find(g => round >= g.from && round <= g.to) || same.at(-1), c = list[g.from], pc = f => f / c.len * 100;
    const order = keys.map(k => ({k, a: c.acts.find(x => x.who === k)?.a ?? 1e9})).sort((x, y) => x.a - y.a).map(x => x.k);
    const start = list.slice(0, g.from).reduce((a, x) => a + x.len, 0), extra = deep && d.ribbon && roundRows(m, d, g.from, start, c.len);
    const line = k => h('div', {class: 'lane', style: `${tint(k, keys)};--s:${pc(300)}%`}, h('span', {class: 'name'}, face(k, 'round'), h('b', {}, hero(k).name)),
      h('div', {class: 'track'}, c.acts.filter(x => x.who === k).map(x => h('span', {class: x.light && 'light', style: `left:${pc(x.a)}%;width:${pc(x.b - x.a)}%`, title: `${x.name}${x.n > 1 ? ' ×' + x.n : ''}, ${sec(x.a)}–${sec(x.b)} ${T('s')}`}, pc(x.b - x.a) > 1.7 && x.t + (x.n > 1 ? x.n : '')))));
    box.replaceChildren(...[
      h('div', {class: 'row spread'}, h('div', {class: 'row'}, h('span', {class: 'dim'}, T('Round')), h('div', {class: 'seg', role: 'group', 'aria-label': T('Round')}, same.map(x => h('button', {'aria-pressed': String(x === g), onclick: () => { round = x.from; draw(); box.querySelector('.seg [aria-pressed=true]').focus(); }}, x.from === x.to ? x.from + 1 : `${x.from + 1}–${x.to + 1}`)))), h('span', {class: 'dim num'}, `${sec(c.len)} ${T('s')}`)),
      h('div', {class: 'lanes', tabindex: '0', role: 'group', 'aria-label': T('Round timeline')}, h('div', {class: 'lane axis'}, h('span', {class: 'name'}), h('div', {class: 'track'}, Array.from({length: Math.ceil(c.len / 300)}, (_, i) => pc(i * 300) < 94 && h('em', {style: `left:${pc(i * 300)}%`}, `${i * 5} ${T('s')}`)))), order.map(line), extra && h('div', {class: 'extra', style: `--s:${pc(300)}%`}, extra.rows)),
      extra && extra.after,
      h('p', {class: 'dim small'}, T('E is a skill, E↓ a held skill, Q a burst, N5 five normal attacks, C a charged attack, D a dash. Times assume an average input delay.')),
      h('div', {}, h('button', {class: 'deep', 'aria-expanded': String(deep), onclick: () => { deep = !deep; draw(); box.querySelector('.deep').focus(); }}, deep ? T('Hide damage and bonuses') : T('Show damage and bonuses of the round'))),
      h('div', {class: 'shares'}, m.heroes.map(x => { const v = d.heroes[x.key] || 0; return h(href ? 'a' : 'div', {class: 'share', href: href && href(x.key), style: tint(x.key, keys)}, face(x.key, 'round'), h('span', {}, h('b', {}, hero(x.key).name), h('span', {class: 'dim small'}, T('C{0}, {1}', x.cons, weapon(x.weapon).name))), h('span', {class: 'num right'}, mean != null && h('b', {}, int(mean * v)), h('span', {class: 'dim small'}, pct(v))), h('u', {}, h('i', {style: `width:${v * 100}%`}))); })),
      more ||= fightSections(m, d, each)].flat().filter(Boolean));
    for (const b of box.querySelectorAll('[data-keep]')) b.addEventListener('click', draw);
  };
  draw();
  return box;
}
const gearCards = heroes => h('div', {class: 'gears'}, heroes.map(x => h('section', {class: 'card gear', style: tint(x.key, heroes.map(y => y.key))}, h('div', {class: 'cap'}, face(x.key), h('h3', {}, hero(x.key).name + twin(x.key), h('span', {class: 'dim small'}, T('C{0}, talents {1}', x.cons, x.talents.join('/'))))),
  h('dl', {}, [[T('Weapon'), x.weapon ? [arm(x.weapon), `${weapon(x.weapon).name}, R${x.refine}`] : T('not selected')], [T('Artifacts'), setsName(x)], [T('Main stats'), [x.sands, x.goblet, x.circlet].map(k => stat(k) || '—').join(' / ')], [T('Free rolls'), rolls(x) || T('none')]].map(([a, b]) => h('div', {}, h('dt', {}, a), h('dd', {}, b)))))));

/** A character's gear without stats. */
const gearKey = x => x.weapon + '|' + x.sets.map(p => p.key + p.count).sort().join();

// --- Team tab

const setsName = x => (x.sets || []).map(p => setName(p.key) + (p.count < 4 ? ` (${p.count})` : '')).join(' + ') || T('no set');
function tabTeam(s, v) {
  const c = v.cur.c;
  return [
    h('div', {class: 'split'}, h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h2', {}, T('Rotation No. {0}', v.cur.n), h('span', {class: 'dim'}, T(' by {0}', author(v.cur.r.author)))), h('span', {}, h('b', {class: 'dps'}, dps(c)), c && plays(c) && h('span', {class: 'dim num'}, ` ± ${int(c.se)} DPS`))),
      c ? score(model(v.cur), plays(c) ? c.mean : null, k => link(`squad/${s.id}/${inSquad(k)}`)) : empty(T('This rotation has not been calculated under these conditions yet.'))),
    h('section', {class: 'card list'}, h('div', {class: 'row spread head'}, h('h2', {}, T('Team rotations')), h('span', {class: 'dim small'}, T('Best build calculated so far'))), v.rows.map(x => rotation(x, v)))),
    c && h('h2', {}, T('Builds')), c && gearCards(c.heroes),
  ];
}
function rotation(x, v) {
  const on = x === v.cur, more = h('div', {class: 'more', hidden: true});
  const head = h('button', {'aria-expanded': 'false', onclick: () => {
    more.hidden = !more.hidden;
    head.setAttribute('aria-expanded', String(!more.hidden));
    if (!more.childNodes.length) more.append(
      h('dl', {class: 'code'}, sameRounds(x.r.circles).map(g => [h('dt', {}, g.from === g.to ? g.from + 1 : `${g.from + 1}–${g.to + 1}`), h('dd', {}, circle(x.r.circles[g.from]))])),
      h('div', {class: 'row'}, !on && h('a', {class: 'btn main', href: here({r: x.r.id})}, T('Select this one')), x.c && h('button', {onclick: guard(() => take(x))}, T('Copy to My teams')), x.c && h('button', {onclick: guard(() => copyConfig(x))}, T('Copy config')), h('span', {class: 'dim small'}, T('Added {0}', lang === 'ru' ? x.r.added.split('-').reverse().join('.') : x.r.added))));
  }}, h('span', {class: 'dps' + (x.c && !plays(x.c) ? ' no' : '')}, dps(x.c)), h('span', {class: 'by'}, author(x.r.author)), h('span', {class: 'text'}, circle(x.r.circles.join('; '))), on && h('span', {class: 'mark'}, T('selected')));
  return h('div', {class: 'rot' + (on ? ' on' : '')}, head, more);
}
const model = x => ({heroes: x.c.heroes, circles: x.r.circles, dry: x.c.energy === 'none'});
async function take(x) {
  const {id} = await call('/api/save', {id: null, name: T('{0}, Base No. {1}', hero(x.r.order[0]).name, x.n), model: model(x), rating: {mean: x.c.mean, se: x.c.se, lag: [0, 10]}});
  await loadOwn();
  go(`#own/${squadId(x.c.heroes.map(y => y.key))}/${encodeURIComponent(id)}`);
  say(site ? T('The team is now in My teams. It is saved in this browser only.') : T('The team is now in My teams. That copy is yours: change its rotation and builds however you like.'));
}
async function drop(x) {
  if (!confirm(T('Delete “{0}”?', x.name))) return;
  await call('/api/remove', {id: x.id});
  localStorage.removeItem(draftKey(x.id));
  await loadOwn();
  if (at().path.length > 1) go('#own'); else await route();
}
const copyConfig = x => copyText(model(x));
async function copyText(m) {
  const {text} = await call('/api/text', m);
  await navigator.clipboard.writeText(text);
  say(T('Config copied.'));
}

// --- Character tab

let every = true; // ranks: with the best rotation or with the selected one
function tabHero(s, v, k) {
  const at = x => x.heroes.find(y => inSquad(y.key) === k), good = v.calcs.filter(plays), list = every ? good : good.filter(c => c.rotation === v.cur.r.id);
  const num = r => v.rows.find(x => x.r.id === r).n;
  // how the teammates' gear differs from the best build
  const others = (c, first) => {
    const v = c.heroes.flatMap((x, i) => { const y = first.heroes[i]; return inSquad(x.key) === k ? [] : [x.weapon !== y.weapon && `${hero(x.key).name}: ${weapon(x.weapon).name}`, gearKey(x).split('|')[1] !== gearKey(y).split('|')[1] && `${hero(x.key).name}: ${x.sets.map(p => setName(p.key)).join(' + ')}`]; }).filter(Boolean);
    return v.length > 0 && h('span', {class: 'dim small', style: 'display:block'}, v.join(', '));
  };
  const table = (name, key, label) => {
    const best = new Map();
    for (const c of list) { const w = key(at(c)); if (!best.has(w)) best.set(w, c); }
    const all = [...best.values()], first = all[0];
    return h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h2', {}, name), h('span', {class: 'dim small'}, all.length > 1 ? T('{0} calculated', all.length) : T('No swaps calculated yet'))), all.length ? h('div', {class: 'ranks'}, all.map(c => h('div', {class: 'rank'},
      h('span', {}, label(at(c)), h('span', {class: 'dim small'}, T(' No. {0}', num(c.rotation))), others(c, first)), h('span', {class: 'num right'}, h('b', {}, int(c.mean)), c !== first && h('span', {class: 'dim small'}, pct(c.mean / first.mean - 1))), h('u', {}, h('i', {style: `width:${c.mean / first.mean * 100}%`}))))) : empty(T('Nothing calculated here yet.')));
  };
  const cls = meta.heroes.find(x => inSquad(x.key) === k)?.class, rest = meta.unknown[cls] || 0;
  const now = list[0] && at(list[0]);
  const swaps = squads.filter(x => x.id !== s.id && !x.heroes.includes(k) && x.heroes.length === s.heroes.length && s.heroes.filter(y => y !== k).every(y => x.heroes.includes(y)));
  return [
    h('section', {class: 'card banner', style: tint(k)}, face(k), h('div', {}, h('h2', {}, hero(k).name), now ? [h('p', {}, T('C{0}, {1}, R{2}', now.cons, weapon(now.weapon).name, now.refine)), h('p', {class: 'dim'}, setsName(now))] : empty(T('Nothing calculated with this rotation yet.'))),
      h('div', {class: 'seg', role: 'group', 'aria-label': T('Rotation used for ranking')}, [[T('Best rotation'), true], [T('Selected rotation'), false]].map(([n, e]) => h('button', {'aria-pressed': String(every === e), onclick: () => { every = e; route(); }}, n)))),
    h('div', {class: 'two three', style: tint(k)}, h('div', {class: 'stack'}, table(T('Weapon'), x => x.weapon, x => [arm(x.weapon), `${weapon(x.weapon).name}, R${x.refine}`]),
      rest > 0 && empty(T('The simulator does not support {0} of this class yet.', many(rest, 'more weapon', 'more weapons')))),
    h('div', {class: 'stack'}, table(T('Artifacts'), x => x.sets.map(p => p.key + p.count).join(), setsName)), h('div', {class: 'stack'}, now && h('section', {class: 'card'}, h('h2', {}, T('Stats in the best build')), stats(now)),
      h('section', {class: 'card'}, h('h2', {}, T('Who can replace them')), swaps.length ? swaps.map(x => { const n = x.heroes.find(y => !s.heroes.includes(y)); return h('a', {class: 'swap', href: link(`squad/${x.id}/${n}`, {r: null, l: null})}, face(n, 'round'), h('span', {}, h('b', {}, hero(n).name), h('span', {class: 'dim small'}, T('same other three, {0}', int(peak(x).mean))))); }) : empty(T('No teams with the same other three characters yet.'))))),
    empty(T('Team stats are refitted after every swap. These are the best results so far, not a ceiling.'))];
}
const STAT = {hp: 'HP', 'hp%': 'HP%', atk: 'ATK', 'atk%': 'ATK%', def: 'DEF', 'def%': 'DEF%', em: 'EM', er: 'ER', cr: 'CRIT Rate', cd: 'CRIT DMG', heal: 'Healing', 'pyro%': 'Pyro', 'hydro%': 'Hydro', 'cryo%': 'Cryo', 'electro%': 'Electro', 'anemo%': 'Anemo', 'geo%': 'Geo', 'dendro%': 'Dendro', 'phys%': 'Physical'};
const stat = k => STAT[k] && T(STAT[k]);
const rolls = x => (x.free || []).map((n, i) => n > 0 && `${stat(meta.subs[i])} +${n}`).filter(Boolean).join(', ');
const stats = x => kv([[T('Sands'), stat(x.sands)], [T('Goblet'), stat(x.goblet)], [T('Circlet'), stat(x.circlet)], [T('Free rolls'), rolls(x)]]);

// --- Calculations tab

/** The calculation button and its progress. It keeps running when another page is opened. */
function countBox(s, d, v) {
  const run = () => {
    const {r} = v.cur, energy = v.energy, level = v.cur.c?.level || {};
    const known = () => d.calcs.filter(c => c.rotation === r.id && c.energy === energy && levelKey(c.level) === v.level);
    countAll(T('{0}, No. {1}', team(s.heroes), v.cur.n), () => engineAsk({plan: {known: known(), energy, level, most: 60}}), async job => {
      const c = await engineAsk({fit: {rotation: r, job, by: 'you'}});
      await call('/api/calc', c);
      if (!d.calcs.some(x => x.id === c.id)) d.calcs.push(c);
      return c;
    });
  };
  const c = counting;
  return h('section', {class: 'card', id: 'count'}, h('h2', {}, T('Calculate on this computer')),
    c.on ? [h('div', {class: 'row spread'}, h('span', {}, T('Running: {0}', c.title)), h('span', {class: 'num'}, T('{0} of {1}', c.done, c.all))), h('div', {class: 'progress', role: 'img', 'aria-label': T('Done {0} of {1}', c.done, c.all)}, h('i', {style: `width:${c.all ? c.done / c.all * 100 : 0}%`})), h('div', {class: 'row'}, h('button', {onclick: stopCount}, T('Stop')), h('span', {class: 'dim small'}, site ? T('You can open other pages here, but keep this tab open. Finished results are saved in this browser.') : T('You can open other pages here, but keep this tab open. Finished results are already in the Base.')))]
      : [empty(T('Single swaps first, then combinations of the best ones. Stats are refitted for every build.')), h('div', {class: 'row'}, h('button', {class: 'main', disabled: !v.cur.c || !plays(v.cur.c), onclick: run}, T('Calculate more')), c.done > 0 && h('span', {class: 'dim small'}, T('{0} calculated last time', c.done)))],
    c.error && h('p', {class: 'dim small'}, T('Last error: {0}', c.error)));
}
function tabCalc(s, d, v) {
  const of = d.calcs.filter(c => c.rotation === v.cur.r.id && c.energy === v.energy && levelKey(c.level) === v.level), c = v.cur.c;
  const n = (k, f) => new Set(of.map(x => f(x.heroes.find(y => inSquad(y.key) === k)))).size;
  return [h('div', {class: 'two'},
    h('section', {class: 'card'}, h('h2', {}, T('Rotation No. {0}: what is calculated', v.cur.n)), h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, T('Character')), h('th', {}, T('Weapons')), h('th', {}, T('Sets')))), h('tbody', {}, s.heroes.map(k => h('tr', {}, h('td', {}, hero(k).name), h('td', {class: 'num'}, n(k, x => x.weapon)), h('td', {class: 'num'}, n(k, x => x.sets.map(p => p.key).join())))))),
      empty(T('Builds with this rotation: {0}, including {1} that combine several swaps.', of.length, of.filter(x => c && x.heroes.filter((y, i) => gearKey(y) !== gearKey(c.heroes[i])).length > 1).length))),
    h('div', {class: 'stack'}, countBox(s, d, v), c && plays(c) && h('section', {class: 'card'}, h('h2', {}, T('How this number was calculated')), kv([['DPS', `${int(c.mean)} ± ${int(c.se)}`], [T('Worst fight'), int(c.min)], [T('All rounds completed'), T('{0} of {1}', c.whole, c.rolls)], ...(c.version > 2 ? [] : [[T('Delay at the end'), c.delay ? many(c.delay, 'frame', 'frames') : T('none')]]), [T('Simulator'), T('{0}, version {1}', c.engine, c.version)], [T('Calculated by'), author(c.by)]]), empty(T('Six rounds, random energy and a delay of 0–10 frames before every action. '), c.version > 2 ? T('The last round lasts as long as rounds two to five on average.') : T('After the last action the fight lasts as long as is optimal, up to 10 s.'), T(' Repeating it gives the same number.')))))];
}

// ---------------------------------------------------------------------------------------------
// My teams. Variants with the same characters form a stack: one tile in the list, a switcher inside.

async function loadOwn() { own = (await call('/api/variants')).items.filter(x => x.mine); }
const edit = x => '#edit/' + encodeURIComponent(x.id);
function stacks() {
  const m = new Map();
  for (const x of own) { const k = squadId(x.heroes); if (!m.has(k)) m.set(k, []); m.get(k).push(x); }
  return [...m].map(([id, v]) => ({id, v: v.sort((a, b) => (b.rating?.mean || 0) - (a.rating?.mean || 0) || b.time - a.time)}));
}
function pageOwn(id, variant) {
  const all = stacks(), s = all.find(x => x.id === id);
  if (id === undefined || !s) return [
    h('div', {class: 'row spread'}, h('h1', {}, T('My teams')), h('a', {class: 'btn main', href: '#edit/new'}, T('Build a team'))),
    all.length ? h('div', {class: 'teams'}, all.map(({id, v}) => h('a', {class: 'card team' + (v.length > 1 ? ' pile' : ''), href: id ? '#own/' + id : edit(v[0])}, h('h2', {}, v[0].name), four(v[0].model.heroes),
      h('span', {class: 'row spread'}, v[0].rating ? h('span', {}, h('b', {class: 'dps'}, int(v[0].rating.mean)), h('span', {class: 'dim'}, ' DPS')) : h('span', {class: 'dim'}, T('not calculated yet')), v.length > 1 && h('span', {class: 'dim'}, many(v.length, 'variant', 'variants'))))))
      : h('section', {class: 'card none'}, h('h2', {}, T('No teams of your own yet')), empty(T('Copy a team from the Base and change it however you like, or build one from scratch. Characters and weapons you do not own in the game are fine too.'), site && ' ' + T('Teams are saved in this browser only.')), h('div', {class: 'row'}, h('a', {class: 'btn main', href: '#squads'}, T('Open the Base')), h('a', {class: 'btn', href: '#edit/new'}, T('Build from scratch')))),
  ];
  const x = s.v.find(y => y.id === decodeURIComponent(variant || '')) || s.v[0], shared = squads.find(y => y.id === id), full = x.model.circles.length > 0 && x.model.heroes.every(y => y.weapon);
  return [
    h('div', {class: 'row spread'}, h('div', {class: 'row'}, h('a', {class: 'btn', href: '#own', 'aria-label': T('Back to My teams')}, '←'), h('h1', {}, x.name)), h('div', {class: 'row'}, h('button', {onclick: guard(() => drop(x))}, T('Delete')), full && h('button', {onclick: guard(() => copyText(x.model))}, T('Copy config')), !site && !unfit(x.model) && h('button', {onclick: () => searchOwn(x)}, T('Find a better rotation')), h('a', {class: 'btn main', href: edit(x)}, draftOf(x.id) ? T('Edit, unsaved changes') : T('Edit')))),
    s.v.length > 1 && h('nav', {class: 'tabs', 'aria-label': T('Team variants')}, s.v.map(y => h('a', {href: `#own/${id}/${encodeURIComponent(y.id)}`, 'aria-current': y === x && 'page'}, h('span', {}, y.name), y.rating && h('span', {class: 'num'}, int(y.rating.mean))))),
    shared && h('div', {class: 'shared'}, h('span', {}, h('b', {}, T('In the Base: ')), T('{0} for this team, up to {1} DPS', many(shared.rotations, 'rotation', 'rotations'), int(peak(shared).mean))), h('a', {class: 'btn', href: '#squad/' + id}, T('Open in the Base'))),
    h('div', {class: 'split'}, h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h2', {}, T('Rotation'), h('span', {class: 'dim'}, x.dry && T(' energy ignored'), x.rating && x.rating.lag + '' !== '0,10' && ' ' + (x.rating.lag[1] ? T('delay {0}–{1} frames', ...x.rating.lag) : T('no input delay')))), x.rating && h('span', {}, h('b', {class: 'dps'}, int(x.rating.mean)), h('span', {class: 'dim num'}, ` ± ${int(x.rating.se)} DPS`))),
      full ? score(x.model, x.rating?.mean ?? null, null, x.rating?.lag) : empty(T('This team is not finished. Open Edit and add what is missing.'))),
    h('div', {class: 'stack'}, h('h2', {}, T('Builds')), gearCards(x.model.heroes))),
  ];
}

// ---------------------------------------------------------------------------------------------

function speak(l) {
  setLang(l);
  nameAll();
  route();
}
let turn = 0;
/** Everything around the page: menu, language, theme. */
function drawFrame() {
  const page = at().path[0] || 'squads';
  const light = localStorage.getItem('theme') === 'light';
  document.documentElement.classList.toggle('light', light);
  document.documentElement.lang = lang;
  $('foot').textContent = T(FOOT);
  $('nav').setAttribute('aria-label', T('Sections'));
  $('nav').replaceChildren(...[['squads', T('Base')], ['heroes', T('Characters')], ['weapons', T('Weapons')], ['artifacts', T('Artifacts')], ['own', T('My teams')]].map(([k, n]) => h('a', {class: k === 'squads' && 'common', href: '#' + k, 'aria-current': (page === k || k === 'squads' && page === 'squad' || k === 'own' && page === 'edit') && 'page'}, n)),
    ...site ? [] : [h('a', {href: '#search', id: 'searching', 'aria-current': page === 'search' && 'page'}, searchTitle())],
    ...counting.on ? [h('span', {class: 'busy small'}, T('Calculating: {0} of {1}', counting.done, counting.all))] : [],
    h('button', {class: 'end', onclick: () => { localStorage.setItem('theme', light ? 'dark' : 'light'); route(); }}, light ? T('Dark theme') : T('Light theme')),
    h('button', {lang: lang === 'ru' ? 'en' : 'ru', onclick: () => speak(lang === 'ru' ? 'en' : 'ru')}, lang === 'ru' ? 'English' : 'Русский'));
  // on a phone the menu is wider than the screen
  const n = $('nav'), on = n.querySelector('[aria-current]');
  if (on) n.scrollLeft = on.offsetLeft - n.offsetLeft - (n.clientWidth - on.offsetWidth) / 2;
}
async function route() {
  const {path} = at(), t = ++turn, page = path[0] || 'squads';
  drawFrame();
  let v;
  try {
    v = page === 'squad' ? await pageSquad(path[1], path[2] || '') : page === 'heroes' ? pageHeroes() : page === 'weapons' ? pageArms() : page === 'artifacts' ? pageArtifacts() : page === 'own' ? pageOwn(path[1], path[2]) : page === 'edit' ? pageEdit(path[1]) : page === 'search' && !site ? pageSearch() : pageSquads();
  } catch (e) {
    v = [h('h1', {}, T('Something went wrong')), h('p', {}, e.message)];
  }
  if (t !== turn) return;
  $('main').replaceChildren(...v.flat().filter(Boolean));
  if (page === 'edit') drawEditor();
  document.title = ($('main').querySelector('h1')?.textContent || 'heimersin') + ' — heimersin';
}
// progress: in full on its own tab, as a line in the menu elsewhere
let drawn = 0;
onCount = end => {
  // only the calculations tab shows the progress; elsewhere a redraw would interrupt typing
  const show = () => at().path[2] === 'calc' ? route() : drawFrame();
  if (end) squads && call('/api/squads').then(v => { squads = v; show(); }).catch(() => {});
  else if (performance.now() - drawn > 400 || !counting.on) { drawn = performance.now(); show(); }
};
addEventListener('beforeunload', e => { if (counting.on) e.preventDefault(); });
addEventListener('hashchange', e => {
  const place = u => (u.split('#')[1] || '').split('?')[0];
  route().then(() => { if (place(e.oldURL) !== place(e.newURL)) scrollTo(0, 0); });
});
(async () => {
  try {
    let v;
    [meta, squads, v] = await Promise.all([call('/api/meta'), call('/api/squads'), call('/api/variants')]);
    own = v.items.filter(x => x.mine);
    for (const x of meta.everyone) everyone[x.key] = x;
    for (const x of [...meta.heroes, ...meta.weapons, ...meta.sets]) pick[x.key] = x;
    for (const x of meta.arms) arms[x.key] = x;
    for (const x of meta.suits) suits[x.key] = x;
    nameAll();
    oldDrafts();
    await route();
    if (!site) watchSearch();
  } catch (e) {
    $('main').replaceChildren(h('h1', {}, T('Something went wrong')), h('p', {}, e.message));
  }
})();
