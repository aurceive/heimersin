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

/** The site without a server (docs/site.md): `site.js` answers instead. */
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
/** A short message at the bottom; `name` and `act` add a button to it. */
function say(text, name, act) {
  $('tip').replaceChildren(text, ...act ? [h('button', {type: 'button', onclick: () => { $('tip').hidden = true; act(); }}, name)] : []);
  $('tip').hidden = false;
  clearTimeout(tipTimer);
  tipTimer = setTimeout(() => { $('tip').hidden = true; }, act ? 9000 : 4500);
}
const guard = f => async (...a) => { try { return await f(...a); } catch (e) { say(e.message); } };

// ---------------------------------------------------------------------------------------------
// Data

let meta, baseTeams, own = [], loaded = {};
/** Names follow the language; both stay available for search. */
function nameAll() {
  for (const x of [everyone, pick, arms, suits].flatMap(Object.values)) { x.ru ??= x.name; x.name = lang === 'ru' ? x.ru : x.en || x.ru; }
}
const teamKey = k => k.replace(/^(aether|lumine)(?=.)/, 'traveler');
/** For sorting keys of characters, weapons or sets from the newest (docs/design.md). What the list does not know yet is newer still. */
const AGE = new Map(RELEASED.map((k, i) => [k, i])), age = k => AGE.get(teamKey(k)) ?? -1, newer = (a, b) => age(a) - age(b);
const teamId = keys => keys.map(teamKey).sort().join('-');
/** `pick` is what the simulator supports; `everyone`, `arms` and `suits` are all characters, weapons and sets. */
const everyone = {}, pick = {}, arms = {}, suits = {};
const character = k => everyone[teamKey(k)] || {key: k, name: k, element: ''};
/** Which twin it is: this matters for gear. */
const twin = k => (k.startsWith('lumine') ? ` (${T('Lumine')})` : k.startsWith('aether') ? ` (${T('Aether')})` : '');
/** Who made or calculated it: the names stored in the data are Russian. */
const author = a => a === 'Пронойя' ? T('Pronoia') : a === 'вы' || a === 'you' ? T('you') : a;
const weapon = k => pick[k] || arms[k] || {name: k, class: ''};
const setName = k => (pick[k] || suits[k])?.name || k;
const teamNames = keys => keys.map(k => character(k).name).join(', ');
/** The result of a calculation. A rotation that cannot be played is a valid answer too. */
const plays = c => 2 * c.whole >= c.rolls;
const dps = c => !c ? '—' : plays(c) ? int(c.mean) : T('unplayable');
const levelKey = l => Object.entries(l || {}).sort().map(([k, c]) => `${k}:${c}`).join(',');
const levelName = l => l ? l.split(',').map(x => { const [k, c] = x.split(':'); return T('{0} C{1} instead of C{2}', character(k).name, c, character(k).cons); }).join(', ') : T('Baseline');

async function baseTeam(id) {
  return loaded[id] ||= await call('/api/team?id=' + encodeURIComponent(id));
}
/** The team's number in lists: the baseline if it has been calculated. */
function peak(s) {
  const usual = s.best.filter(b => b.energy === 'usual');
  return usual.find(b => !levelKey(b.level)) || usual[0] || s.best[0];
}

// ---------------------------------------------------------------------------------------------
// Addresses: #base, #base/<team>/<tab>?r=<rotation>&e=<energy>&l=<level>, #characters, #own, #edit/<variant>/<tab>

// The query is decoded by URLSearchParams only: a search text may have `&` or `?` in it.
const at = (hash = under ?? location.hash) => { const [p, ...q] = hash.slice(1).split('?'); return {path: decodeURIComponent(p).split('/'), q: new URLSearchParams(q.join('?'))}; };
function link(path, q = {}) {
  const u = new URLSearchParams(at().q);
  for (const [k, v] of Object.entries(q)) { if (v == null || v === '' || v === false) u.delete(k); else u.set(k, v === true ? '1' : v); }
  const s = u.toString();
  return '#' + path + (s ? '?' + s : '');
}
const go = u => { location.hash = u.slice(1); };
const here = q => link(at().path.join('/'), q);

// --- The windows of a character and of a weapon have addresses, #characters/<key> and #weapons/<key>. A window stands over
// the page it was opened from, which stays as it was: that page is still the one `at()` tells about. Opened by the address
// alone, it stands over its own list.

/** The page behind the window, if the window was opened from one. */
let under = null;
const characterHref = k => '#characters/' + teamKey(k), weaponHref = k => '#weapons/' + k;
const WINDOWS = {
  characters: {known: k => everyone[k], name: k => character(k).name, open: k => ownCharacter(k)},
  weapons: {known: k => arms[k], name: k => weapon(k).name, open: k => weaponWindow(k)},
};
/** The window the address asks for: {page, key, name, open}. */
function windowAt(hash = location.hash) {
  const [page, key] = at(hash).path, w = WINDOWS[page];
  return w && w.known(key) ? {page, key, name: () => w.name(key), open: () => w.open(key)} : null;
}
/** The window was closed by itself: the address follows. Its entry remembers the page it was opened from. */
function leaveWindow() {
  if (history.state?.over !== undefined) return history.back();
  const {page} = windowAt();
  under = null;
  history.replaceState(null, '', listHref(page));
  if (behind) { behind = false; route(); } else { drawFrame(); nameTab(); }
}
const nameTab = (name = $('main').querySelector('h1')?.textContent) => { document.title = (name || 'heimersin') + ' — heimersin'; };
// --- Lists keep their filters and order in the address (docs/pages.md): `#weapons?q=sky&star=5`. Only what differs from the
// start is written. The address is replaced, never added to, so that Back does not go through every change.

// field of the state: [name in the address, kind, what is allowed]
const TEAM_FIELDS = sorts => ({q: ['q', 'text'], who: ['c', 'set'], el: ['el', 'set'], have: ['have', 'flag'], sort: ['sort', 'one', sorts], up: ['up', 'flag']});
const LISTS = Object.fromEntries(Object.entries({
  base: [baseList, TEAM_FIELDS(['dps', 'rotations', 'name'])],
  own: [ownList, TEAM_FIELDS(['time', 'dps', 'name'])],
  characters: [characterView, {all: ['show', 'show'], q: ['q', 'text'], el: ['el', 'set'], kind: ['kind', 'set'], star: ['star', 'nums'], sort: ['sort', 'one', ['level', 'cons', 'star', 'base', 'age']], up: ['up', 'flag']}],
  weapons: [armView, {all: ['show', 'show'], order: ['by', 'one', ['age', 'star', 'atk']], q: ['q', 'text'], kind: ['kind', 'set'], star: ['star', 'nums'], worn: ['worn', 'bools'], lock: ['lock', 'bools'], sort: ['sort', 'one', ['level', 'star', 'refine', 'atk', 'age']], up: ['up', 'flag']}],
  artifacts: [sift, {set: ['set', 'text'], slot: ['slot', 'set'], main: ['main', 'set'], sub: ['sub', 'set'], count: ['count', 'set'], star: ['star', 'nums'], lock: ['lock', 'bools'], worn: ['worn', 'bools'], who: ['who', 'text'], from: ['from', 'num'], to: ['to', 'num'], twins: ['twins', 'flag'], sort: ['sort', 'one', ['crit', 'worth', 'level', 'star', 'set']], up: ['up', 'flag']}],
}).map(([page, [v, fields]]) => [page, {v, fields, start: structuredClone(v)}]));

/** The address of a list as it was left. */
function listHref(page) {
  const {v, fields, start} = LISTS[page], u = new URLSearchParams();
  for (const [f, [name, kind]] of Object.entries(fields)) {
    const x = v[f];
    if (kind === 'set' || kind === 'nums' || kind === 'bools') { if (x.size) u.set(name, [...x].join(',')); }
    else if (kind === 'flag') { if (x) u.set(name, '1'); }
    else if (kind === 'show') { if (x != null && x !== !mine[page].length) u.set(name, x ? 'all' : 'mine'); }
    else if (x !== '' && x !== start[f]) u.set(name, x);
  }
  const s = u.toString();
  return '#' + page + (s ? '?' + s : '');
}
const CHOICES = {el: () => ELEMENT, kind: () => CLASS, slot: () => SLOT, main: () => GOOD_STAT, sub: () => ROLL, count: () => ROLL};
/** Set a list as the address says; what it does not name is as at the start. */
function readList() {
  const {path, q} = at(), page = path[0] || 'base', list = (!path[1] || page in WINDOWS) && LISTS[page];
  if (!list) return;
  if (path[1] && !WINDOWS[page].known(path[1])) history.replaceState(null, '', '#' + page + (q.size ? '?' + q : ''));
  const {v, fields, start} = list;
  for (const [f, [name, kind, allowed]] of Object.entries(fields)) {
    const s = q.get(name), some = () => s ? s.split(',') : [];
    // what is not among the choices is dropped, or the list would be empty for no visible reason
    const known = x => !CHOICES[f] || Object.hasOwn(CHOICES[f](), x);
    v[f] = kind === 'set' ? new Set(some().filter(known)) : kind === 'nums' ? new Set(some().map(Number).filter(n => Number.isInteger(n) && n > 0 && n < 6)) : kind === 'bools' ? new Set(some().filter(x => x === 'true' || x === 'false').map(x => x === 'true'))
      : kind === 'flag' ? s === '1' : kind === 'show' ? (s === 'all' ? true : s === 'mine' ? false : null)
      : kind === 'num' ? (s == null || Number.isNaN(+s) ? start[f] : +s) : kind === 'one' ? (allowed.includes(s) ? s : start[f]) : s ?? '';
  }
  // one Traveler in a team, whichever twin and element a link names
  if (v.who instanceof Set) v.who = new Set([...v.who].map(teamKey));
}
/** Write the list that is on the screen into its address. */
function keepList() {
  const page = at().path[0] || 'base';
  // while a window is open, the address is the window's
  if (under !== null || at().path[1] || !LISTS[page]) return;
  const to = listHref(page);
  if (to !== location.hash && !(page === 'base' && to === '#base' && !location.hash)) history.replaceState(history.state, '', to);
  for (const a of document.querySelectorAll(`a[data-page="${page}"]`)) a.setAttribute('href', to);
}

// ---------------------------------------------------------------------------------------------
// Shared pieces

/** A character's color is the element's; a second one of the same element is paler, to tell them apart. */
function tint(k, team) {
  const e = character(k).element, keys = (team || []).map(teamKey), i = keys.slice(0, Math.max(0, keys.indexOf(teamKey(k)))).filter(x => character(x).element === e).length;
  return `--c:${i ? `color-mix(in oklab,var(--${e}),var(--ink) ${i * 38}%)` : `var(--${e || 'dim'})`};--g:var(--${e || 'dim'}-g)`;
}
/** Twins share one picture across all elements; the Traveler with no twin named gets Lumine's. */
const twinKey = k => k.replace(/^(aether|lumine).+/, '$1').replace(/^traveler.*/, 'lumine');
/** A picture from `ui/img`, if there is one. They all come from the game. */
const picture = (group, key) => meta.img?.[group]?.includes(key) && h('img', {src: `/img/${group}/${key}.webp`, alt: '', loading: 'lazy'});
const face = (k, cls = '', ...more) => h('span', {class: 'face ' + cls, style: tint(k), 'aria-hidden': 'true'}, picture('characters', twinKey(k)) || h('b', {}, character(k).name.slice(0, cls === 'round' ? 2 : 1)), more);
const arm = k => picture('weapons', k) && h('span', {class: 'arm', 'aria-hidden': 'true'}, picture('weapons', k));
const kv = rows => h('dl', {class: 'kv'}, rows.map(([a, b]) => [h('dt', {}, a), h('dd', {}, b)]));
const empty = (...x) => h('p', {class: 'dim'}, ...x);
const ELEMENT = {pyro: 'Pyro', hydro: 'Hydro', electro: 'Electro', cryo: 'Cryo', anemo: 'Anemo', geo: 'Geo', dendro: 'Dendro'};
/** A round's code, colored by character. */
function roundCode(c) {
  return c.split(/([a-z_]\w*)/i).map(w => {
    const k = meta.alias[w] || w, e = everyone[teamKey(k)];
    return e && pick[k] ? h('span', {style: `color:var(--${e.element});font-weight:600`}, w) : w;
  });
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

async function pageTeam(id, tab) {
  const s = baseTeams.find(x => x.id === id);
  if (!s) return [h('h1', {}, T('No such team')), h('a', {href: '#base'}, T('All teams'))];
  const d = await baseTeam(id), v = view(d), saved = own.filter(x => teamId(x.characters) === id);
  const tabs = [['', T('Team')], ...s.characters.map(k => [k, character(k).name, k]), ['calc', T('Calculations')]];
  const now = tabs.some(t => t[0] === tab) ? tab : '';
  const choose = (name, label, list, value) => h('label', {}, label, h('select', {onchange: e => go(here({[name]: e.target.value}))}, list.map(([k, n]) => h('option', {value: k, selected: k === value}, n))));
  const c = v.cur.c;
  return [
    h('div', {class: 'desk-top'}, h('div', {class: 'desk-head'}, h('a', {class: 'btn tool', href: listHref('base'), 'aria-label': T('Back to the Base'), title: T('Back to the Base')}, icon('back')), h('h1', {}, teamNames(s.characters)), h('span', {class: 'chip'}, T('Base'))),
    h('div', {class: 'desk-bar'}, h('nav', {class: 'tabs', 'aria-label': T('Team tabs')}, tabs.map(([k, n, who]) => h('a', {class: who && 'who', href: link(`base/${id}${k && '/' + k}`), 'aria-current': k === now && 'page', 'aria-label': n}, who ? face(who, 'round') : icon(k ? 'tune' : 'team'), h('span', {}, n)))),
      h('div', {class: 'row desk-dps'}, h('b', {class: 'dps'}, dps(c)), c && plays(c) && h('span', {class: 'dim num small'}, `± ${int(c.se)} DPS`)))),
    h('div', {class: 'row strip'},
      choose('r', T('Rotation'), v.rows.map(x => [x.r.id, T('No. {0}, {1}', x.n, dps(x.c))]), v.cur.r.id),
      choose('e', T('Energy'), [['', T('normal')], ['none', T('from zero')]], v.energy === 'none' ? 'none' : ''),
      v.levels.length > 1 && choose('l', T('Constellations'), v.levels.map(l => [l, levelName(l)]), v.level),
      resonanceLine(s.characters), h('div', {class: 'row strip-end'}, saved.length > 0 && h('a', {class: 'btn', href: deskLink(saved[0].id), title: saved.map(x => x.name).join(', ')}, icon('team'), T('Open mine')),
        c && [tool('search', T('Find a better rotation'), () => searchDialog({model: model(v.cur), name: T('{0}, Base No. {1}', character(v.cur.r.order[0]).name, v.cur.n)})), tool('link', T('Share'), b => openMenu(b.currentTarget, shareItems({name: T('{0}, Base No. {1}', character(v.cur.r.order[0]).name, v.cur.n), model: model(v.cur)}), {label: T('Share')}), {'aria-haspopup': 'true'}), act('copy', T('Copy to My teams'), guard(() => take(v.cur)), 'main')])),
    ...(now === '' ? tabTeam(s, v) : now === 'calc' ? tabCalc(s, d, v) : tabCharacter(s, v, now)),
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
const KEYS = {skill: ['E', 'Skill'], burst: ['Q', 'Burst'], attack: ['N', 'Normal attacks'], charge: ['C', 'Charged attack'], dash: ['D', 'Dash'], jump: ['J', 'Jump'], walk: ['W', 'Walk'], high_plunge: ['P', 'Plunge'], aim: ['A', 'Aimed shot']};
function keyName(e) {
  const p = e.params || {}, [t, n] = (KEYS[e.action] || [e.action, e.action]).map(x => T(x));
  return e.action !== 'skill' ? [t, n] : p.unseal ? [t + p.unseal, T('Skill, seal {0}', p.unseal)] : p.hold ? ['E↓', T('Hold skill')] : [t, n];
}
/** Actions by round: [{len, acts: [{who, t, name, a, b, n}]}]; consecutive attacks form one block. */
function roundSpans(d) {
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
/** Identical consecutive rounds share one button, such as 2–6. In a played fight those with conditions may differ. */
function sameRounds(rounds, played) {
  const out = [];
  rounds.forEach((c, i) => { const l = out.at(-1); if (l && rounds[l.from] === c && !(played && !plain(c))) l.to = i; else out.push({from: i, to: i}); });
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
function timeline(m, d, mean, href, each, brief = false) {
  const box = h('div', {class: 'stack'}), keys = m.characters.map(x => x.key), sec = f => point((f / 60).toFixed(1));
  let more; // sections about the whole fight do not change with the round
  const draw = () => {
    const list = roundSpans(d), same = sameRounds(m.rounds, true).filter(g => g.from < list.length), g = same.find(g => round >= g.from && round <= g.to) || same.at(-1), c = list[g.from], pc = f => f / c.len * 100;
    const order = keys.map(k => ({k, a: c.acts.find(x => x.who === k)?.a ?? 1e9})).sort((x, y) => x.a - y.a).map(x => x.k);
    const start = list.slice(0, g.from).reduce((a, x) => a + x.len, 0), extra = !brief && deep && d.ribbon && roundRows(m, d, g.from, start, c.len);
    const line = k => h('div', {class: 'lane', style: `${tint(k, keys)};--s:${pc(300)}%`}, h('span', {class: 'name'}, face(k, 'round'), h('b', {}, character(k).name)),
      h('div', {class: 'track'}, c.acts.filter(x => x.who === k).map(x => h('span', {class: x.light && 'light', style: `left:${pc(x.a)}%;width:${pc(x.b - x.a)}%`, title: `${x.name}${x.n > 1 ? ' ×' + x.n : ''}, ${sec(x.a)}–${sec(x.b)} ${T('s')}`}, pc(x.b - x.a) > 1.7 && x.t + (x.n > 1 ? x.n : '')))));
    box.replaceChildren(...[
      h('div', {class: 'row spread'}, h('div', {class: 'row'}, h('span', {class: 'dim'}, T('Round')), h('div', {class: 'seg', role: 'group', 'aria-label': T('Round')}, same.map(x => h('button', {'aria-pressed': String(x === g), onclick: () => { round = x.from; draw(); box.querySelector('.seg [aria-pressed=true]').focus(); }}, x.from === x.to ? x.from + 1 : `${x.from + 1}–${x.to + 1}`)))), h('span', {class: 'dim num'}, `${sec(c.len)} ${T('s')}`)),
      h('div', {class: 'lanes', tabindex: '0', role: 'group', 'aria-label': T('Round timeline')}, h('div', {class: 'lane axis'}, h('span', {class: 'name'}), h('div', {class: 'track'}, Array.from({length: Math.ceil(c.len / 300)}, (_, i) => pc(i * 300) < 94 && h('em', {style: `left:${pc(i * 300)}%`}, `${i * 5} ${T('s')}`)))), order.map(line), extra && h('div', {class: 'extra', style: `--s:${pc(300)}%`}, extra.rows)),
      ...brief ? [] : [extra && extra.after,
      h('p', {class: 'dim small'}, T('E is a skill, E↓ a held skill, Q a burst, N5 five normal attacks, C a charged attack, D a dash. Times assume an average input delay.')),
      h('div', {}, h('button', {class: 'deep', 'aria-expanded': String(deep), onclick: () => { deep = !deep; draw(); box.querySelector('.deep').focus(); }}, deep ? T('Hide damage and bonuses') : T('Show damage and bonuses of the round'))),
      h('div', {class: 'shares'}, m.characters.map(x => { const v = d.characters[x.key] || 0; return h(href ? 'a' : 'div', {class: 'share', href: href && href(x.key), style: tint(x.key, keys)}, face(x.key, 'round'), h('span', {}, h('b', {}, character(x.key).name), h('span', {class: 'dim small'}, T('C{0}, {1}', x.cons, weapon(x.weapon).name))), h('span', {class: 'num right'}, mean != null && h('b', {}, int(mean * v)), h('span', {class: 'dim small'}, pct(v))), h('u', {}, h('i', {style: `width:${v * 100}%`}))); })),
      more ||= fightSections(m, d, each)]].flat().filter(Boolean));
    for (const b of box.querySelectorAll('[data-keep]')) b.addEventListener('click', draw);
  };
  draw();
  return box;
}
/** A character's gear without stats. */
const gearKey = x => x.weapon + '|' + x.sets.map(p => p.key + p.count).sort().join();

// --- Team tab

const setsName = x => (x.sets || []).map(p => setName(p.key) + (p.count < 4 ? ` (${p.count})` : '')).join(' + ') || T('no set');
function tabTeam(s, v) {
  const c = v.cur.c;
  return [
    c && members(c.characters, x => ({href: link(`base/${s.id}/${teamKey(x.key)}`), ...wearsOwn(x)})),
    h('div', {class: 'split'}, h('section', {class: 'card'}, h('h2', {}, T('Rotation No. {0}', v.cur.n), h('span', {class: 'dim'}, T(' by {0}', author(v.cur.r.author)))),
      c ? score(model(v.cur), plays(c) ? c.mean : null, k => link(`base/${s.id}/${teamKey(k)}`)) : empty(T('This rotation has not been calculated under these conditions yet.'))),
    h('section', {class: 'card list'}, h('div', {class: 'row spread head'}, h('h2', {}, T('Team rotations')), h('span', {class: 'dim small'}, T('Best build calculated so far'))), v.rows.map(x => rotation(x, v)))),
  ];
}
function rotation(x, v) {
  const on = x === v.cur, more = h('div', {class: 'more', hidden: true});
  const head = h('button', {'aria-expanded': 'false', onclick: () => {
    more.hidden = !more.hidden;
    head.setAttribute('aria-expanded', String(!more.hidden));
    if (!more.childNodes.length) more.append(
      h('dl', {class: 'code'}, sameRounds(x.r.rounds).map(g => [h('dt', {}, g.from === g.to ? g.from + 1 : `${g.from + 1}–${g.to + 1}`), h('dd', {}, roundCode(x.r.rounds[g.from]))])),
      h('div', {class: 'row'}, !on && h('a', {class: 'btn main', href: here({r: x.r.id})}, T('Select this one')), x.c && h('button', {onclick: guard(() => take(x))}, T('Copy to My teams')), x.c && h('button', {onclick: guard(() => copyConfig(x))}, T('Copy config')), h('span', {class: 'dim small'}, T('Added {0}', lang === 'ru' ? x.r.added.split('-').reverse().join('.') : x.r.added))));
  }}, h('span', {class: 'dps' + (x.c && !plays(x.c) ? ' no' : '')}, dps(x.c)), h('span', {class: 'by'}, author(x.r.author)), h('span', {class: 'text'}, roundCode(x.r.rounds.join('; '))), on && h('span', {class: 'mark'}, T('selected')));
  return h('div', {class: 'rot' + (on ? ' on' : '')}, head, more);
}
const model = x => ({characters: x.c.characters, rounds: x.r.rounds, dry: x.c.energy === 'none'});
async function take(x) {
  const {id} = await call('/api/save', {id: null, name: T('{0}, Base No. {1}', character(x.r.order[0]).name, x.n), model: model(x), rating: {mean: x.c.mean, se: x.c.se, lag: [0, 10]}});
  await loadOwn();
  go(deskLink(id));
  say(site ? T('The team is now in My teams. It is saved in this browser only.') : T('The team is now in My teams. That copy is yours: change its rotation and builds however you like.'));
}
const copyConfig = x => copyText(model(x));
async function copyText(m) {
  const {text} = await call('/api/text', m);
  await navigator.clipboard.writeText(text);
  say(T('Config copied.'));
}

// --- Character tab

let every = true; // ranks: with the best rotation or with the selected one
function tabCharacter(s, v, k) {
  const at = x => x.characters.find(y => teamKey(y.key) === k), good = v.calcs.filter(plays), list = every ? good : good.filter(c => c.rotation === v.cur.r.id);
  const num = r => v.rows.find(x => x.r.id === r).n;
  // how the teammates' gear differs from the best build
  const others = (c, first) => {
    const v = c.characters.flatMap((x, i) => { const y = first.characters[i]; return teamKey(x.key) === k ? [] : [x.weapon !== y.weapon && `${character(x.key).name}: ${weapon(x.weapon).name}`, gearKey(x).split('|')[1] !== gearKey(y).split('|')[1] && `${character(x.key).name}: ${x.sets.map(p => setName(p.key)).join(' + ')}`]; }).filter(Boolean);
    return v.length > 0 && h('span', {class: 'dim small', style: 'display:block'}, v.join(', '));
  };
  const table = (name, key, label) => {
    const best = new Map();
    for (const c of list) { const w = key(at(c)); if (!best.has(w)) best.set(w, c); }
    const all = [...best.values()], first = all[0];
    return h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h2', {}, name), h('span', {class: 'dim small'}, all.length > 1 ? T('{0} calculated', all.length) : T('No swaps calculated yet'))), all.length ? h('div', {class: 'ranks'}, all.map(c => h('div', {class: 'rank'},
      h('span', {}, label(at(c)), h('span', {class: 'dim small'}, T(' No. {0}', num(c.rotation))), others(c, first)), h('span', {class: 'num right'}, h('b', {}, int(c.mean)), c !== first && h('span', {class: 'dim small'}, pct(c.mean / first.mean - 1))), h('u', {}, h('i', {style: `width:${c.mean / first.mean * 100}%`}))))) : empty(T('Nothing calculated here yet.')));
  };
  const cls = meta.characters.find(x => teamKey(x.key) === k)?.class, rest = meta.unknown[cls] || 0;
  const now = list[0] && at(list[0]);
  const swaps = baseTeams.filter(x => x.id !== s.id && !x.characters.includes(k) && x.characters.length === s.characters.length && s.characters.filter(y => y !== k).every(y => x.characters.includes(y)));
  return [
    now ? memberCard(now, wearsOwn(now)) : h('section', {class: 'card'}, h('h2', {}, character(k).name), empty(T('Nothing calculated with this rotation yet.'))),
    h('div', {class: 'row spread'}, h('h2', {}, T('What else was tried')), h('div', {class: 'seg', role: 'group', 'aria-label': T('Rotation used for ranking')}, [[T('Best rotation'), true], [T('Selected rotation'), false]].map(([n, e]) => h('button', {'aria-pressed': String(every === e), onclick: () => { every = e; route(); }}, n)))),
    h('div', {class: 'two three', style: tint(k)}, h('div', {class: 'stack'}, table(T('Weapon'), x => x.weapon, x => [arm(x.weapon), arms[x.weapon] ? h('a', {class: 'link', href: weaponHref(x.weapon)}, weapon(x.weapon).name) : weapon(x.weapon).name, `, R${x.refine}`]),
      rest > 0 && empty(T('Not tried yet: {0} of this class.', many(rest, 'more weapon', 'more weapons')))),
    h('div', {class: 'stack'}, table(T('Artifacts'), x => x.sets.map(p => p.key + p.count).join(), setsName)), h('div', {class: 'stack'},
      h('section', {class: 'card'}, h('h2', {}, T('Who can replace them')), swaps.length ? swaps.map(x => { const n = x.characters.find(y => !s.characters.includes(y)); return h('a', {class: 'swap', href: link(`base/${x.id}/${n}`, {r: null, l: null})}, face(n, 'round'), h('span', {}, h('b', {}, character(n).name), h('span', {class: 'dim small'}, T('same other three, {0}', int(peak(x).mean))))); }) : empty(T('No teams with the same other three characters yet.'))))),
    empty(T('Team stats are refitted after every swap. These are the best results so far, not a ceiling.'))];
}
const STAT = {hp: 'HP', 'hp%': 'HP%', atk: 'ATK', 'atk%': 'ATK%', def: 'DEF', 'def%': 'DEF%', em: 'EM', er: 'ER', cr: 'CRIT Rate', cd: 'CRIT DMG', heal: 'Healing', 'pyro%': 'Pyro', 'hydro%': 'Hydro', 'cryo%': 'Cryo', 'electro%': 'Electro', 'anemo%': 'Anemo', 'geo%': 'Geo', 'dendro%': 'Dendro', 'phys%': 'Physical'};
const stat = k => STAT[k] && T(STAT[k]);

// --- Calculations tab

/** The calculation button and its progress. It keeps running when another page is opened. */
function countBox(s, d, v) {
  const run = () => {
    const {r} = v.cur, energy = v.energy, level = v.cur.c?.level || {};
    const known = () => d.calcs.filter(c => c.rotation === r.id && c.energy === energy && levelKey(c.level) === v.level);
    countAll(T('{0}, No. {1}', teamNames(s.characters), v.cur.n), () => engineAsk({plan: {known: known(), energy, level, most: 60}}), async job => {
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
  const n = (k, f) => new Set(of.map(x => f(x.characters.find(y => teamKey(y.key) === k)))).size;
  return [h('div', {class: 'two'},
    h('section', {class: 'card'}, h('h2', {}, T('Rotation No. {0}: what is calculated', v.cur.n)), h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, T('Character')), h('th', {}, T('Weapons')), h('th', {}, T('Sets')))), h('tbody', {}, s.characters.map(k => h('tr', {}, h('td', {}, character(k).name), h('td', {class: 'num'}, n(k, x => x.weapon)), h('td', {class: 'num'}, n(k, x => x.sets.map(p => p.key).join())))))),
      empty(T('Builds with this rotation: {0}, including {1} that combine several swaps.', of.length, of.filter(x => c && x.characters.filter((y, i) => gearKey(y) !== gearKey(c.characters[i])).length > 1).length))),
    h('div', {class: 'stack'}, countBox(s, d, v), c && plays(c) && h('section', {class: 'card'}, h('h2', {}, T('How this number was calculated')), kv([['DPS', `${int(c.mean)} ± ${int(c.se)}`], [T('Worst fight'), int(c.min)], [T('All rounds completed'), T('{0} of {1}', c.whole, c.rolls)], [T('Simulator'), T('{0}, version {1}', c.engine, c.version)], [T('Game version'), c.game || '7.3'], [T('Calculated by'), author(c.by)]]), empty(T('Six rounds, random energy and a delay of 0–10 frames before every action. '), T('The last round lasts as long as one of rounds two to five, whichever gives the most DPS. The enemy is level 105.'), T(' Repeating it gives the same number.')))))];
}

// ---------------------------------------------------------------------------------------------

function speak(l) {
  setLang(l);
  nameAll();
  route();
}
let turn = 0;
/** The pages of the inventory. On a phone the menu has one item for them, and they are tabs of each other. */
const INVENTORY = [['characters', 'people', 'Characters'], ['weapons', 'blade', 'Weapons'], ['artifacts', 'flower', 'Artifacts']];
let inventoryPage = 'characters'; // the one looked at last
const inventoryTabs = now => h('nav', {class: 'tabs inventory-tabs', 'aria-label': T('Inventory')}, INVENTORY.map(([k, ic, n]) => h('a', {href: listHref(k), 'data-page': k, 'aria-current': k === now && 'page'}, icon(ic), T(n))));
/** Everything around the page: menu, language, theme. */
function drawFrame() {
  const page = at().path[0] || 'base';
  const light = localStorage.getItem('theme') === 'light';
  document.documentElement.classList.toggle('light', light);
  document.documentElement.lang = lang;
  $('foot').textContent = T(FOOT);
  $('nav').setAttribute('aria-label', T('Sections'));
  const tab = (k, ic, n, count, on) => h('a', {class: k === 'base' && 'common', id: k === 'search' && 'searching', 'data-page': k, href: LISTS[k] ? listHref(k) : '#' + k, 'aria-current': on && 'page'}, icon(ic), h('span', {}, n), count != null && h('span', {class: 'count num'}, int(count)));
  const inventory = INVENTORY.some(x => x[0] === page);
  if (inventory) inventoryPage = page;
  // own teams and the search come before the things they are made of; on a wide screen those are three items, on a phone one
  const things = INVENTORY.map(([k, ic, n]) => { const a = tab(k, ic, T(n), mine[k].length, page === k); a.classList.add('wide-only'); return a; });
  const one = tab(inventoryPage, 'bag', T('Inventory'), null, inventory);
  one.classList.add('phone-only');
  $('nav').replaceChildren(
    tab('base', 'base', T('Base'), baseTeams?.length, page === 'base'),
    tab('own', 'team', T('My teams'), own.length, page === 'own' || page === 'edit'),
    tab('search', 'search', searchTitle(), null, page === 'search'),
    h('i', {class: 'menu-line', 'aria-hidden': 'true'}), ...things, one,
    ...counting.on ? [h('span', {class: 'busy small'}, T('Calculating: {0} of {1}', counting.done, counting.all))] : []);
  const old = localStorage.getItem('mine:copy');
  $('settings').replaceChildren(h('button', {type: 'button', 'aria-haspopup': 'true', 'aria-label': T('Settings'), onclick: e => openMenu(e.currentTarget, [
    T('Language'), {text: 'English', lang: 'en', now: lang === 'en', on: () => speak('en')}, {text: 'Русский', lang: 'ru', now: lang === 'ru', on: () => speak('ru')}, null,
    T('Theme'), ...[['dark', T('Dark')], ['light', T('Light')]].map(([k, n]) => ({text: n, now: light === (k === 'light'), on: () => { localStorage.setItem('theme', k); route(); }})), null,
    T('Your characters, weapons and artifacts'), {icon: 'upload', text: T('Import'), on: importMine}, ...hasMine() ? [{icon: 'download', text: T('Export'), note: old && T('there are changes'), on: exportMine}] : [], ...hasMine() || own.length ? [{icon: 'copy', text: T('Back up everything'), note: many(own.length, 'team', 'teams'), on: backUp}] : []])}, icon('gear'), h('span', {}, T('Settings')), icon('down'), old && h('i', {class: 'dot'})));
  // on a phone the menu is wider than the screen
  const n = $('nav'), on = [...n.querySelectorAll('[aria-current]')].find(x => x.offsetWidth);
  if (on) n.scrollLeft = on.offsetLeft - n.offsetLeft - (n.clientWidth - on.offsetWidth) / 2;
}
async function route() {
  const {path} = at(), t = ++turn, page = path[0] || 'base';
  drawFrame();
  let v;
  try {
    v = page === 'base' && path[1] ? await pageTeam(path[1], path[2] || '') : page === 'characters' ? pageCharacters() : page === 'weapons' ? pageArms() : page === 'artifacts' ? pageArtifacts() : page === 'own' ? pageOwn(path[1], path[2]) : page === 'edit' ? pageEdit(path[1]) : page === 'take' ? await pageTake(path[1] || '') : page === 'search' ? pageSearch() : pageTeams();
  } catch (e) {
    v = [h('h1', {}, T('Something went wrong')), h('p', {}, e.message)];
  }
  if (t !== turn) return;
  $('main').replaceChildren(...v.flat().filter(Boolean));
  drawEditor();
  nameTab(windowAt()?.name());
}
// progress: in full on its own tab, as a line in the menu elsewhere
let drawn = 0;
onCount = end => {
  // only the calculations tab shows the progress; elsewhere a redraw would interrupt typing
  const show = () => at().path[2] === 'calc' ? route() : drawFrame();
  if (end) baseTeams && call('/api/teams').then(v => { baseTeams = v; show(); }).catch(() => {});
  else if (performance.now() - drawn > 400 || !counting.on) { drawn = performance.now(); show(); }
};
addEventListener('beforeunload', e => { if (counting.on || job?.running || hunt?.running) e.preventDefault(); });
addEventListener('hashchange', e => {
  // still loading: the start draws whatever the address says by then
  if (!meta) return;
  const old = new URL(e.oldURL).hash, w = windowAt();
  if (w) {
    // a new entry: remember where it was opened from, so that closing goes back there
    if (!history.state) history.replaceState({over: old}, '');
    // from one window to another the page behind stays
    if (windowAt(old)) under ??= old;
    else if (history.state?.over === old) under = old;
    // reached through the history from elsewhere: the page on the screen is not the one behind it
    else { under = null; readList(); route(); }
    w.open();
    drawFrame();
    nameTab(w.name());
    return;
  }
  const back = under !== null && location.hash === under;
  under = null;
  // the page is still there, as it was left
  if (back && !behind) { drawFrame(); nameTab(); return; }
  behind = false;
  const place = u => (u.split('#')[1] || '').split('?')[0];
  readList();
  route().then(() => { if (!back && place(e.oldURL) !== place(e.newURL)) scrollTo(0, 0); });
});
(async () => {
  try {
    let v;
    [meta, baseTeams, v] = await Promise.all([call('/api/meta'), call('/api/teams'), call('/api/variants')]);
    for (const x of meta.everyone) everyone[x.key] = x;
    for (const x of [...meta.characters, ...meta.weapons, ...meta.sets]) pick[x.key] = x;
    for (const x of meta.arms) arms[x.key] = x;
    for (const x of meta.suits) suits[x.key] = x;
    nameAll();
    own = settleOwn(v.items.filter(x => x.mine));
    oldDrafts();
    readList();
    await route();
    windowAt()?.open();
  } catch (e) {
    $('main').replaceChildren(h('h1', {}, T('Something went wrong')), h('p', {}, e.message));
  }
})();
