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
const tried = {};
/** What the Base has tried with a team outside its own conditions (docs/base.md, "Trials"): `calcs`, one for each weapon, in the form of
    its calculations and marked `trial`, `mains`, other main stats of each character, `pulls`, the use of five-star copies, and `raises`, what talents, levels and artifacts are worth. Null if there is nothing. */
async function baseTrials(id) {
  if (tried[id] !== undefined) return tried[id];
  const t = await call('/api/trials?id=' + encodeURIComponent(id));
  const dressed = (x, s) => s ? {...x, sands: s[0], goblet: s[1], circlet: s[2], free: s[3]} : x;
  return tried[id] = t && {rotation: t.rotation, mean: t.mean, characters: t.characters, mains: t.mains, pulls: t.pulls, raises: t.raises, calcs: t.weapons.map(w => ({trial: true, rotation: t.rotation, energy: 'usual', level: {}, engine: t.engine, version: t.version, mean: w.mean, other: w.other, rolls: 1, whole: +(w.mean > 0),
    characters: t.characters.map((x, i) => ({...dressed(x, w.stats?.[i]), ...i === w.who && {weapon: w.key, refine: w.refine, params: w.params || {}}})), who: teamKey(t.characters[w.who].key)}))};
}
/** The team's number in lists: the baseline if it has been calculated. */
function peak(s) {
  const usual = s.best.filter(b => b.energy === 'usual');
  return usual.find(b => !levelKey(b.level)) || usual[0] || s.best[0];
}

// ---------------------------------------------------------------------------------------------
// Addresses: #base, #base/<team>/<tab>?r=<rotation>&e=<energy>&l=<level>, #characters, #own, #edit/<variant>/<tab>

// The query is decoded by URLSearchParams only: a search text may have `&` or `?` in it.
// a broken address such as one with a lone % is read as it stands, and is then nobody's page
const decoded = s => { try { return decodeURIComponent(s); } catch { return s; } };
const at = (hash = under ?? location.hash) => { const [p, ...q] = hash.slice(1).split('?'); return {path: decoded(p).split('/'), q: new URLSearchParams(q.join('?'))}; };
function link(path, q = {}) {
  const u = new URLSearchParams(at().q);
  for (const [k, v] of Object.entries(q)) { if (v == null || v === '' || v === false) u.delete(k); else u.set(k, v === true ? '1' : v); }
  const s = u.toString();
  return '#' + path + (s ? '?' + s : '');
}
// from over a window without an address the new page takes the place of its entry, so that Back does not stop there twice
const go = u => { if (guarded === null) location.hash = u.slice(1); else { guarded = null; location.replace(u); } };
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
// A window without an address, such as that of an artifact, is given an entry in the history of its own, so that Back closes
// it and the page stays. `guarded` is that entry's address, or null.
let guarded = null;
const openTiles = () => document.querySelector('dialog.pick-window[open]');
/** Called when a window has opened or closed. */
function syncGuard() {
  // a window with an address has its entry already; what is opened over it, inside it, needs one like any other
  const d = $('dialog'), open = openTiles() || d?.open && (!windowAt() || d.back);
  if (open && guarded === null) { guarded = location.hash; history.pushState({...history.state, layer: true}, ''); }
  else if (!open && guarded !== null) { guarded = null; history.back(); }
}
addEventListener('popstate', () => {
  if (guarded === null) return;
  guarded = null;
  const tiles = openTiles();
  if (tiles) tiles.close();
  else { if ($('dialog')?.open) shut(); syncGuard(); }
});
addEventListener('click', e => {
  const a = guarded !== null && e.button === 0 && !e.ctrlKey && !e.metaKey && !e.shiftKey && e.target.closest('a[href^="#"]');
  if (a) { e.preventDefault(); go(a.getAttribute('href')); }
}, true);

// Back to the Base and to My teams from one of their teams returns to the same place of the list
history.scrollRestoration = 'manual';
let drawnPage = null;
const listSpots = {};

/** The window was closed by itself: the address follows. Its entry remembers the page it was opened from. */
function leaveWindow() {
  if (history.state?.over !== undefined) {
    // closed together with what was over it, which has an entry too
    const n = guarded === null ? 1 : 2;
    guarded = null;
    return history.go(-n);
  }
  const {page} = windowAt();
  under = null;
  history.replaceState(null, '', listHref(page));
  if (behind) { behind = false; route(); } else { drawFrame(); nameTab(); }
}
const nameTab = (name = pageName()) => { document.title = (name || 'heimersin') + ' — heimersin'; };
/** The page by its heading, without the counter; a team also by the open tab, a run by its team. */
function pageName() {
  const {path: [page, id, tab]} = at(), h1 = $('main').querySelector('h1'), name = h1 && [...h1.childNodes].filter(n => !n.classList?.contains('num')).map(n => n.textContent).join('').trim();
  if ((page === 'base' && id || page === 'edit') && $('main').querySelector('.desk-top')) return `${tab === 'rotation' ? T('Rotation') : tab === 'analysis' ? T('Analysis') : tab ? character(tab).name : T('Team')} · ${name}`;
  const job = page === 'search' && id === 'rotation' && jobShown();
  return job ? `${name} · ${jobName(job)}` : name;
}
/** An address that leads nowhere is replaced with the page shown in its place. */
const correct = to => history.replaceState(history.state, '', to);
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

// without an inventory nobody has a level to be ordered by
Object.defineProperty(LISTS.characters.start, 'sort', {get: () => mine.characters.length ? 'level' : 'age'});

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
  if (page === 'artifacts' && v.who && !everyone[v.who]) v.who = '';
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
  // the address of a tab that is renamed stays good
  if (tab === 'calc') { tab = 'analysis'; history.replaceState(null, '', link(`base/${id}/${tab}`)); }
  const tabs = [['', T('Team'), 'team'], ...s.characters.map(k => [k, character(k).name, '', k]), ['rotation', T('Rotation'), 'sort'], ['analysis', T('Analysis'), 'tune']];
  const now = tabs.some(t => t[0] === tab) ? tab : '';
  if (tab !== now) correct(link(`base/${id}`));
  const choose = (name, label, list, value) => h('label', {}, label, h('select', {onchange: e => go(here({[name]: e.target.value}))}, list.map(([k, n]) => h('option', {value: k, selected: k === value}, n))));
  const c = v.cur.c;
  return [
    h('div', {class: 'desk-top'}, h('div', {class: 'desk-head'}, h('a', {class: 'btn tool', href: listHref('base'), 'aria-label': T('Back to the Base'), title: T('Back to the Base')}, icon('back')), h('h1', {}, teamNames(s.characters)), h('span', {class: 'chip'}, T('Base'))),
    h('div', {class: 'desk-bar'}, h('nav', {class: 'tabs', 'aria-label': T('Team tabs')}, tabs.map(([k, n, ic, who]) => h('a', {class: who && 'who', href: link(`base/${id}${k && '/' + k}`), 'aria-current': k === now && 'page', title: who && n, 'aria-label': n}, who ? face(who, 'round') : icon(ic), h('span', {}, n)))),
      h('div', {class: 'row desk-dps'}, h('b', {class: 'dps'}, dps(c)), c && plays(c) && h('span', {class: 'dim num small'}, `± ${int(c.se)} DPS`)))),
    h('div', {class: 'row strip'},
      v.rows.length > 1 && choose('r', T('Rotation'), v.rows.map(x => [x.r.id, T('No. {0}, {1}', x.n, dps(x.c))]), v.cur.r.id),
      choose('e', T('Energy'), [['', T('normal')], ['none', T('from zero')]], v.energy === 'none' ? 'none' : ''),
      v.levels.length > 1 && choose('l', T('Constellations'), v.levels.map(l => [l, levelName(l)]), v.level),
      resonanceLine(s.characters), h('div', {class: 'row strip-end'}, saved.length > 0 && h('a', {class: 'btn', href: deskLink(saved[0].id, tabIn(now, saved[0].characters)), title: saved.map(x => x.name).join(', ')}, icon('team'), T('Open mine')),
        c && [tool('search', T('Find a better rotation'), () => searchBase(s, d, v)), tool('link', T('Share'), b => openMenu(b.currentTarget, shareItems({name: T('{0}, Base No. {1}', character(v.cur.r.order[0]).name, v.cur.n), model: model(v.cur)}), {label: T('Share')}), {'aria-haspopup': 'true'}), act('copy', T('Copy to My teams'), guard(() => take(v.cur, now)), 'main')])),
    ...(now === '' ? tabTeam(s, v) : now === 'rotation' ? tabRotation(s, v) : now === 'analysis' ? await tabAnalysis(s, d, v) : await tabCharacter(s, v, now)),
  ];
}

/** A character's gear without stats. */
const gearKey = x => x.weapon + '|' + x.sets.map(p => p.key + p.count).sort().join();

// --- Team tab

const setsName = x => (x.sets || []).map(p => setName(p.key) + (p.count < 4 ? ` (${p.count})` : '')).join(' + ') || T('no set');
function tabTeam(s, v) {
  const c = v.cur.c;
  return [
    c && members(c.characters, x => ({href: link(`base/${s.id}/${teamKey(x.key)}`), armLink: true, ...wearsOwn(x)})),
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
      h('dl', {class: 'code'}, sameRounds(x.r.rounds).map(g => [h('dt', {}, g.from === g.to ? g.from + 1 : `${g.from + 1}–${g.to + 1}`), h('dd', {}, roundText(x.r.rounds[g.from], x.r.order))])),
      h('div', {class: 'row'}, !on && h('a', {class: 'btn main', href: here({r: x.r.id})}, T('Select this one')), x.c && h('button', {onclick: guard(() => take(x))}, T('Copy to My teams')), x.c && h('button', {onclick: guard(() => copyConfig(x))}, T('Copy config')), h('span', {class: 'dim small'}, T('Added {0}', lang === 'ru' ? x.r.added.split('-').reverse().join('.') : x.r.added))));
  }}, h('span', {class: 'dps' + (x.c && !plays(x.c) ? ' no' : '')}, dps(x.c)), h('span', {class: 'by'}, author(x.r.author)), h('span', {class: 'text'}, sameRounds(x.r.rounds).map((g, i) => [i > 0 && ' -> ', roundText(x.r.rounds[g.from], x.r.order)])), on && h('span', {class: 'mark'}, T('selected')));
  return h('div', {class: 'rot' + (on ? ' on' : '')}, head, more);
}
const model = x => ({characters: x.c.characters, rounds: x.r.rounds, dry: x.c.energy === 'none'});
/** The Traveler is named by element in the Base, such as `travelercryo`, and may be a twin in a build, such as `lumine`. */
const sameCharacter = (a, b) => teamKey(a) === teamKey(b) || [a, b].every(k => /^(traveler|lumine|aether)/.test(k));
/** The same tab in the other kind of team, whose characters are `keys`. */
const tabIn = (tab, keys) => !tab || tab === 'rotation' || tab === 'analysis' ? tab : keys.find(k => sameCharacter(k, tab));
/** Take a ranked rotation with its best build as an own team, and open it on the same tab. */
async function take(x, tab) {
  const {id} = await call('/api/save', {id: null, name: T('{0}, Base No. {1}', character(x.r.order[0]).name, x.n), model: model(x), rating: {mean: x.c.mean, se: x.c.se, lag: [0, 10]}});
  await loadOwn();
  go(deskLink(id, tabIn(tab, x.c.characters.map(y => y.key))));
  say(site ? T('The team is now in My teams. It is saved in this browser only.') : T('The team is now in My teams. That copy is yours: change its rotation and builds however you like.'));
}
const copyConfig = x => copyText(model(x));
async function copyText(m) {
  const {text} = await call('/api/text', m);
  await navigator.clipboard.writeText(text);
  say(T('Config copied.'));
}

// --- Rotation tab

function tabRotation(s, v) {
  const x = v.cur, c = x.c, m = unpack({characters: c?.characters || s.characters.map(key => ({key})), rounds: x.r.rounds});
  return [
    h('div', {class: 'row spread'}, h('h2', {}, T('Rotation No. {0}', x.n), h('span', {class: 'dim'}, T(' by {0}', author(x.r.author)))), h('div', {class: 'row'}, looksBar(route), h('button', {type: 'button', onclick: () => copyForStellar(m.rounds, m.characters.map(y => y.key))}, T('Copy for Stellar')), c && h('button', {type: 'button', onclick: guard(() => copyConfig(x))}, T('Copy config')))),
    h('div', {class: 'rounds'}, sameRounds(m.rounds).map(g => readRound(m, g, k => link(`base/${s.id}/${teamKey(k)}`)))),
    c ? h('section', {class: 'card'}, h('h2', {class: 'unseen'}, T('Fight timeline')), score(model(x), plays(c) ? c.mean : null, k => link(`base/${s.id}/${teamKey(k)}`)))
      : empty(T('This rotation has not been calculated under these conditions yet.')),
  ];
}

// --- Character tab

let every = true; // ranks: with the best rotation or with the selected one
const openRanks = new Set(); // the rankings shown in full
let armsAll = true; // weapons outside the baseline too
async function tabCharacter(s, v, k) {
  // these are for the best rotation in the usual conditions only
  let tries = null, failed = false, apart = v.energy !== 'usual' || !!v.level;
  if (!apart) try { tries = await baseTrials(s.id); } catch { failed = true; }
  if (tries && !every && tries.rotation !== v.cur.r.id) { tries = null; apart = true; }
  const at = x => x.characters.find(y => teamKey(y.key) === k), good = v.calcs.filter(plays), list = every ? good : good.filter(c => c.rotation === v.cur.r.id);
  const num = r => v.rows.find(x => x.r.id === r).n;
  // how the teammates' gear differs from the best build
  const others = (c, first) => {
    const v = c.characters.flatMap((x, i) => { const y = first.characters[i]; return teamKey(x.key) === k ? [] : [x.weapon !== y.weapon && `${character(x.key).name}: ${weapon(x.weapon).name}`, gearKey(x).split('|')[1] !== gearKey(y).split('|')[1] && `${character(x.key).name}: ${x.sets.map(p => setName(p.key)).join(' + ')}`]; }).filter(Boolean);
    return v.length > 0 && h('span', {class: 'dim small', style: 'display:block'}, v.join(', '));
  };
  const table = (kind, name, key, label, list, bar) => {
    const best = new Map();
    for (const c of list) { const w = key(at(c)); if (!best.has(w)) best.set(w, c); }
    const all = [...best.values()], first = all.find(c => !c.trial) || all[0], top = all[0], open = `${k}:${kind}`, some = openRanks.has(open) ? all : all.filter((c, i) => i < 8 || c === first); // what the rest is compared with is always there
    return h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h2', {}, name), h('span', {class: 'dim small'}, all.length > 1 ? T('{0} calculated', all.length) : T('No swaps calculated yet'))), bar, all.length ? [h('div', {class: 'ranks'}, some.map(c => h('div', {class: 'rank'},
      h('span', {}, label(at(c)), h('span', {class: 'row tight dim small' + (kind === 'weapon' ? ' rank-note' : ' rank-no')}, kind === 'weapon' && mains(at(c)), h('span', {}, T(' No. {0}', num(c.rotation)).trim(), c.trial && ','), c.trial && h('span', {}, T('outside the baseline'))), others(c, first)), h('span', {class: 'num right'}, h('b', {}, int(c.mean)), c !== first && h('span', {class: 'dim small'}, (c.mean > first.mean ? '+' : '') + pct(c.mean / first.mean - 1))), h('u', {}, h('i', {style: `width:${c.mean / top.mean * 100}%`}))))),
      all.length > 8 && h('button', {type: 'button', class: 'quiet', onclick: () => { toggle(openRanks, open); route(); }}, openRanks.has(open) ? T('Only the best') : T('Show all: {0}', all.length))] : empty(T('Nothing calculated here yet.')));
  };
  const cls = meta.characters.find(x => teamKey(x.key) === k)?.class, rest = meta.unknown[cls] || 0;
  const now = list[0] && at(list[0]), more = (tries?.calcs || []).filter(c => c.who === k).map(c => every && c.other ? {...c, rotation: c.other[0], mean: c.other[1], whole: 1} : c), playable = more.filter(plays);
  const arming = armsAll ? [...list, ...playable].sort((a, b) => b.mean - a.mean) : list, mains = x => ['sands', 'goblet', 'circlet'].map(f => h('span', {title: stat(x[f])}, statIcon(x[f]), h('span', {class: 'unseen'}, stat(x[f]))));
  const kinds = more.length > 0 && h('div', {class: 'seg', role: 'group', 'aria-label': T('Weapons')}, [[T('All'), true], [T('Baseline'), false]].map(([n, e]) => h('button', {type: 'button', 'aria-pressed': String(armsAll === e), onclick: () => { armsAll = e; route(); }}, n)));
  const lacks = failed || apart ? [] : [!tries?.pulls && character(k).rarity === 5 && T('Constellations'), !tries?.raises && T('Talents, levels and artifacts')].filter(Boolean);
  const swaps = baseTeams.filter(x => x.id !== s.id && !x.characters.includes(k) && x.characters.length === s.characters.length && s.characters.filter(y => y !== k).every(y => x.characters.includes(y)));
  return [
    now ? memberCard(now, {...wearsOwn(now), armLink: true}) : h('section', {class: 'card'}, h('h2', {}, character(k).name), empty(T('Nothing calculated with this rotation yet.'))),
    h('div', {class: 'row spread'}, h('h2', {}, T('What to replace it with')), h('div', {class: 'seg', role: 'group', 'aria-label': T('Rotation used for ranking')}, [[T('Best rotation'), true], [T('Selected rotation'), false]].map(([n, e]) => h('button', {'aria-pressed': String(every === e), onclick: () => { every = e; route(); }}, n)))),
    h('div', {class: 'two three', style: tint(k)}, h('div', {class: 'stack'}, table('weapon', T('Weapons'), x => x.weapon + x.refine, x => [arm(x.weapon), arms[x.weapon] ? h('a', {class: 'link', href: weaponHref(x.weapon)}, weapon(x.weapon).name) : weapon(x.weapon).name, `, R${x.refine}`], arming, kinds),
      more.length ? empty(T('Outside the baseline are five-star weapons, limited ones and other refinements. The DPS of the team is counted without them.'), more.length > playable.length && ' ' + T('Cannot play this rotation: {0}', more.length - playable.length))
        : failed ? h('p', {class: 'dim'}, T('The other weapons did not load.'), ' ', h('button', {type: 'button', onclick: () => route()}, T('Try again')))
        : rest > 0 && empty(apart ? T('Other weapons are calculated for the best rotation with normal energy.') : T('Other weapons are not calculated for this team yet.'))),
    h('div', {class: 'stack'}, table('sets', T('Artifact sets'), x => x.sets.map(p => p.key + p.count).join(), setsName, list)), h('div', {class: 'stack'}, consCard(tries, k, failed ? T('The constellations did not load.') : apart && T('Constellations are calculated for the best rotation with normal energy.')), mainsCard(tries, k, failed ? T('The main stats did not load.') : apart ? T('Main stats are calculated for the best rotation with normal energy.') : T('Nothing calculated here yet.')),
      h('section', {class: 'card'}, h('h2', {}, T('Who can replace them')), swaps.length ? swaps.map(x => { const n = x.characters.find(y => !s.characters.includes(y)); return h('a', {class: 'swap', href: link(`base/${x.id}/${n}`, {r: null, l: null})}, face(n, 'round'), h('span', {}, h('b', {}, character(n).name), h('span', {class: 'dim small'}, T('same other three, {0}', int(peak(x).mean))))); }) : empty(T('No teams with the same other three characters yet.'))))),
    levelsCard(tries, k, failed ? T('The Base did not answer') : apart && T('Calculated for the best rotation with normal energy only.')),
    list[0] && h('section', {class: 'card'}, h('h2', {class: 'unseen'}, T('Fight timeline')), score({characters: list[0].characters, rounds: v.rows.find(x => x.r.id === list[0].rotation).r.rounds, dry: list[0].energy === 'none'}, list[0].mean, x => link(`base/${s.id}/${teamKey(x)}`), undefined, true)),
    empty(T('Team stats are refitted after every swap. These are the best results so far, not a ceiling.'), lacks.length > 0 && ' ' + T('Not calculated for this team: {0}.', lacks.join(', ').toLowerCase()))];
}
/** What each constellation of a five-star character gives the team. */
function consCard(tries, k, why) {
  if (character(k).rarity !== 5) return false;
  const p = tries?.pulls, i = p ? p.characters.findIndex(x => teamKey(x.key) === k) : -1, rows = i < 0 ? [] : tries.pulls.sets.filter(x => x.list.length === 1 && x.list[0].who === i && x.list[0].cons).sort((a, b) => a.copies - b.copies);
  const top = Math.max(...rows.map(x => x.mean)), lacks = i < 0 ? [] : tries.pulls.lacking.filter(x => x[0] === i).map(x => T('C{0}', x[1]));
  if (!p && !why) return false; // the line at the end of the tab says so
  return h('section', {class: 'card'}, h('h2', {}, T('Constellations')), rows.length > 0 && h('div', {class: 'ranks'}, rows.map(x => h('div', {class: 'rank'}, h('span', {}, h('b', {}, T('C{0}', x.list[0].cons)), x.other && h('span', {class: 'dim small'}, ' ', T('another rotation'))),
    h('span', {class: 'num right'}, h('b', {}, int(x.mean)), h('span', {class: 'dim small'}, signed(x.mean / p.mean - 1))), h('u', {}, h('i', {style: `width:${x.mean / top * 100}%`}))))),
    empty(rows.length ? T('The DPS of the team with the constellation and all before it, compared with C{0}.', p.characters[i].cons) : lacks.length ? null : why), lacks.length > 0 && empty(T('Not in the simulator yet: {0}', lacks.join(', '))));
}
const signed = x => (x > 0 ? '+' : '') + pct(x);
let morePulls = false;
/** The best use of one to six five-star copies, counted in advance. */
function pullsCard(s, tries, why) {
  const p = tries?.pulls, base = p?.mean, sets = p?.sets.filter(x => x.mean > base) || [], top = Math.max(1, ...sets.map(x => x.mean)) - base, list = p?.characters;
  const what = b => h('a', {class: 'pull', href: link(`base/${s.id}/${teamKey(list[b.who].key)}`)}, face(teamKey(list[b.who].key), 'round'), h('span', {class: 'unseen'}, character(teamKey(list[b.who].key)).name, ' '), b.weapon ? h('span', {}, weapon(b.weapon[0]).name, ' ', h('span', {class: 'dim num'}, `R${b.weapon[1]}`)) : h('b', {}, T('C{0}', b.cons)));
  const line = (x, more) => h('div', {class: 'pull-row' + (more ? ' runner' : '')}, h('span', {class: 'num dim'}, more ? '' : '×' + x.copies), h('span', {class: 'row'}, x.list.map(what), x.other && h('span', {class: 'dim small'}, T('another rotation'))), h('b', {class: 'num good', title: int(x.mean) + ' DPS'}, signed(x.mean / base - 1)),
    tool('copy', T('Copy to My teams with it'), guard(() => takePulls(s, p, x))), !more && h('i', {class: 'bar', style: `width:${(x.mean - base) / top * 100}%`}));
  const rows = [1, 2, 3, 4, 5, 6].map(n => sets.filter(x => x.copies === n).slice(0, 3)).filter(v => v.length);
  return h('section', {class: 'card stack'}, h('h2', {}, T('What to pull for')), rows.length ? [h('p', {class: 'dim small'}, T('The best use of one to six five-star copies, constellations and weapons together, compared with {0} DPS of the best rotation at the baseline.', int(base))),
    h('div', {class: 'pulls'}, rows.flatMap(v => [line(v[0]), ...morePulls ? v.slice(1).map(x => line(x, true)) : []])),
    rows.some(v => v.length > 1) && h('button', {type: 'button', class: 'quiet', id: 'more-pulls', onclick: () => { morePulls = !morePulls; route(); setTimeout(() => focusOn($('more-pulls')), 50); }}, morePulls ? T('Only the best') : T('Show the runners-up')),
    p.lacking.length > 0 && h('p', {class: 'dim small'}, T('Not in the simulator yet: {0}', list.map((x, i) => [x, p.lacking.filter(y => y[0] === i).map(y => T('C{0}', y[1]))]).filter(x => x[1].length).map(([x, v]) => `${character(teamKey(x.key)).name} ${v.join(', ')}`).join('; ')))] : empty(why));
}
/** The team with the purchases, their stats and their rotation as an own one. */
async function takePulls(s, p, x) {
  let characters = p.characters.map((y, i) => { const [sands, goblet, circlet, free] = x.stats[i]; return {...clone(y), sands, goblet, circlet, free}; });
  for (const b of x.list) { const y = characters[b.who]; if (b.cons) y.cons = b.cons; if (b.weapon) Object.assign(y, {weapon: b.weapon[0], refine: b.weapon[1], params: clone(pick[b.weapon[0]]?.params || {})}); }
  if (x.other) characters = x.other[0].map(k => characters.find(y => y.key === k));
  const rounds = x.other ? x.other[1] : loaded[s.id].rotations.find(r => r.id === p.rotation).rounds;
  const {id} = await call('/api/save', {id: null, name: x.list.map(b => `${character(teamKey(p.characters[b.who].key)).name} ${b.weapon ? 'R' + b.weapon[1] : 'C' + b.cons}`).join(', '), model: {characters, rounds, dry: false}, rating: {mean: x.mean, se: 0, lag: [0, 10]}});
  await loadOwn();
  go(deskLink(id));
  say(T('The team is now in My teams.'));
}
/** The gain of a change, or a dash where the rotation cannot be played with it. */
const worthText = (mean, base) => mean > 0 ? h('b', {class: 'num ' + (Math.abs(mean / base - 1) < .0015 ? 'dim' : mean > base ? 'good' : 'bad')}, signed(mean / base - 1)) : h('span', {class: 'dim', title: T('The rotation cannot be played with it')}, '—');
const whatOf = x => Object.entries(x.what)[0];
/** What the talents, levels and artifacts of a character are worth in the team. */
function levelsCard(tries, k, why) {
  const p = tries?.raises, i = p ? p.characters.findIndex(x => teamKey(x.key) === k) : -1, mine = i < 0 ? [] : p.rows.filter(x => x.who === i);
  const row = (name, list) => h('div', {class: 'try-row'}, h('span', {class: 'try-who'}, name), list.map(([n, x]) => h('span', {class: 'try'}, h('span', {}, n), x ? worthText(x.mean, p.mean) : h('span', {class: 'dim'}, T('now')))));
  const of = (kind, f = () => true) => mine.filter(x => whatOf(x)[0] === kind && f(whatOf(x)[1])).map(x => [whatOf(x)[1], x]), gear = of('gear').map(([v, x]) => [T(GEAR_LEVELS.find(([l]) => l === v[0])[1]), v[0] === ROLLS ? null : x]); // the team wears good ones
  if (!p && !why) return false;
  return h('section', {class: 'card stack'}, h('h2', {}, T('Talents, levels and artifacts')), mine.length ? [h('p', {class: 'dim small'}, T('The DPS of the team with one thing changed. Now the talents are at 10, the levels at 90, the artifacts good.')),
    h('div', {class: 'tries'}, Object.values(TALENTS).map((name, n) => row(T(name), of('talent', v => v[0] === n).map(([v, x]) => [v[1], x]))), row(T('Level'), of('level')), row(T('Weapon level'), of('arm')), row(T('Artifacts'), gear)), mine.some(x => !x.mean) && h('p', {class: 'dim small'}, '— ', T('the rotation cannot be played with it, usually for lack of energy'))] : empty(why));
}
/** One more average roll of every stat, the best first. */
function rollsCard(s, tries) {
  const p = tries?.raises, rows = (p?.rows || []).filter(x => whatOf(x)[0] === 'roll' && x.mean / p.mean > 1.0005).sort((a, b) => b.mean - a.mean).slice(0, 12);
  return rows.length > 0 && h('section', {class: 'card stack'}, h('h2', {}, T('What raises the team’s damage')), h('p', {class: 'dim small'}, T('One more average roll of a substat.')), h('div', {class: 'steps-up'}, rows.map(x => {
    const icon1 = whatOf(x)[1], k = teamKey(p.characters[x.who].key);
    return h('a', {class: 'step', href: link(`base/${s.id}/${k}`), style: tint(k)}, face(k, 'round'), h('span', {class: 'unseen'}, character(k).name, ' '), h('span', {class: 'cut'}, statIcon(icon1), ' ', stepName({icon: icon1}), ' ', h('span', {class: 'dim num'}, stepNote({icon: icon1}))), h('b', {class: 'num good'}, signed(x.mean / p.mean - 1)), h('i', {class: 'bar', style: `width:${(x.mean - p.mean) / (rows[0].mean - p.mean) * 100}%`}));
  })));
}
/** Main stats of a character in the best build of the team, best first, or `why` there are none. */
function mainsCard(tries, k, why) {
  const i = tries ? tries.characters.findIndex(x => teamKey(x.key) === k) : -1, rows = i < 0 ? [] : tries.mains.filter(m => m.who === i), top = rows[0]?.mean;
  return h('section', {class: 'card'}, h('h2', {}, T('Main stats')), rows.length < 2 ? empty(why) : [h('div', {class: 'ranks'}, rows.slice(0, 6).map(m => h('div', {class: 'rank'}, h('span', {class: 'mains-row'}, m.stats.slice(0, 3).map(s => h('span', {class: 'row tight'}, statIcon(s), stat(s)))),
    h('span', {class: 'num right'}, h('b', {}, m.mean === top ? T('best') : pct(m.mean / top - 1))), h('u', {}, h('i', {style: `width:${m.mean / top * 100}%`}))))),
    empty(T('Sands, goblet and circlet with {0}. The substats are fitted to each choice, the teammates stay the same.', weapon(tries.characters[i].weapon).name))]);
}
const STAT = {hp: 'HP', 'hp%': 'HP%', atk: 'ATK', 'atk%': 'ATK%', def: 'DEF', 'def%': 'DEF%', em: 'EM', er: 'ER', cr: 'CRIT Rate', cd: 'CRIT DMG', heal: 'Healing', 'pyro%': 'Pyro', 'hydro%': 'Hydro', 'cryo%': 'Cryo', 'electro%': 'Electro', 'anemo%': 'Anemo', 'geo%': 'Geo', 'dendro%': 'Dendro', 'phys%': 'Physical'};
const stat = k => STAT[k] && T(STAT[k]);

// --- Analysis tab

/** The calculation button and its progress. It keeps running when another page is opened. */
function countBox(s, d, v) {
  const {r} = v.cur, energy = v.energy, level = v.cur.c?.level || {}, key = [s.id, r.id, energy, v.level].join('|'), n = v.cur.n;
  const run = () => {
    const known = () => d.calcs.filter(c => c.rotation === r.id && c.energy === energy && levelKey(c.level) === v.level);
    return countAll({key, name: () => T('More builds'), about: () => T('{0}, No. {1}', teamNames(s.characters), n), href: location.hash}, () => engineAsk({plan: {known: known(), energy, level, most: 60}}), async job => {
      const c = await engineAsk({fit: {rotation: r, job, by: 'you'}});
      await call('/api/calc', c);
      if (!d.calcs.some(x => x.id === c.id)) d.calcs.push(c);
    });
  };
  const c = counted.get(key), on = countOn(c), waits = on && c.turn.state === 'waiting';
  return h('section', {class: 'card', id: 'count'}, h('h2', {}, T('Calculate on this computer')),
    waits ? h('div', {class: 'row'}, inPlace(c.turn), h('button', {onclick: () => { stopCount(c); setTimeout(() => focusOn($('count')?.querySelector('button')), 50); }}, T('Do not start')))
      : on ? [h('div', {class: 'row spread'}, h('span', {}, c.turn.state === 'paused' ? T('Paused for a short calculation') : T('Running')), h('span', {class: 'num'}, T('{0} of {1}', c.done, c.all))), h('div', {class: 'progress', role: 'img', 'aria-label': T('Done {0} of {1}', c.done, c.all)}, h('i', {style: `width:${c.all ? c.done / c.all * 100 : 0}%`})), h('div', {class: 'row'}, h('button', {disabled: c.stop, onclick: () => stopCount(c)}, c.stop ? T('Stopping…') : T('Stop')), h('span', {class: 'dim small'}, site ? T('You can open other pages here, but keep this tab open. Finished results are saved in this browser.') : T('You can open other pages here, but keep this tab open. Finished results are already in the Base.')))]
      : [empty(T('Single swaps first, then combinations of the best ones. Stats are refitted for every build.')), h('div', {class: 'row'}, h('button', {class: 'main', disabled: !v.cur.c || !plays(v.cur.c), onclick: run}, T('Calculate more')), h('span', {class: 'dim small'}, c?.done > 0 ? T('{0} calculated last time', c.done) : willWait()))],
    c?.error && h('p', {class: 'dim small'}, T('Last error: {0}', c.error)));
}
async function tabAnalysis(s, d, v) {
  let tries = null, why = T('Not calculated for this team. A copy of it in My teams can count it: Copy and ask below, then What to pull for.');
  try { tries = await baseTrials(s.id); } catch { why = T('The Base did not answer'); }
  const of = d.calcs.filter(c => c.rotation === v.cur.r.id && c.energy === v.energy && levelKey(c.level) === v.level), c = v.cur.c;
  const n = (k, f) => new Set(of.map(x => f(x.characters.find(y => teamKey(y.key) === k)))).size;
  // the questions about a team are asked of an own one, so the button makes a copy
  const ask = h('section', {class: 'card stack'}, h('h2', {}, T('Ask about this team')), h('ul', {class: 'asks dim'}, ['What raises the team’s damage', 'What to pull for', 'How good the artifacts are', 'Who else could play'].map(q => h('li', {}, T(q)))),
    h('div', {class: 'row'}, h('button', {type: 'button', disabled: !c, onclick: guard(() => take(v.cur, 'analysis'))}, icon('copy'), T('Copy and ask'))));
  return [h('div', {class: 'analysis'}, pullsCard(s, tries, why),
    h('section', {class: 'card'}, h('h2', {}, T('Rotation No. {0}: what is calculated', v.cur.n)), h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, T('Character')), h('th', {}, T('Weapons')), h('th', {}, T('Sets')))), h('tbody', {}, s.characters.map(k => h('tr', {}, h('td', {}, h('a', {class: 'link', href: link(`base/${s.id}/${k}`)}, character(k).name)), h('td', {class: 'num'}, n(k, x => x.weapon)), h('td', {class: 'num'}, n(k, x => x.sets.map(p => p.key).join())))))),
      empty(T('Builds with this rotation: {0}, including {1} that combine several swaps.', of.length, of.filter(x => c && x.characters.filter((y, i) => gearKey(y) !== gearKey(c.characters[i])).length > 1).length))),
    rollsCard(s, tries), countBox(s, d, v), ask,
    c && plays(c) && h('section', {class: 'card'}, h('h2', {}, T('How this number was calculated')), kv([['DPS', `${int(c.mean)} ± ${int(c.se)}`], [T('Worst fight'), int(c.min)], [T('All rounds completed'), T('{0} of {1}', c.whole, c.rolls)], [T('Simulator'), T('{0}, version {1}', c.engine, c.version)], [T('Game version'), c.game || '7.3'], [T('Calculated by'), author(c.by)]]), empty(T('Six rounds, random energy and a delay of 0–10 frames before every action. '), T('The last round lasts as long as one of rounds two to five, whichever gives the most DPS. The enemy is level 105.'), T(' Repeating it gives the same number.'))))];
}

// ---------------------------------------------------------------------------------------------

function speak(l) {
  setLang(l);
  nameAll();
  route();
}
let turn = 0;
/** The pages of the inventory. Up to 1100 px wide the menu has one item for them, and they are tabs of each other. */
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
  const tab = (k, ic, n, count, on) => h('a', {class: k === 'base' && 'common', 'data-page': k, href: LISTS[k] ? listHref(k) : '#' + k, 'aria-current': on && 'page'}, icon(ic), h('span', {}, n), count != null && h('span', {class: 'count num'}, int(count)));
  const inventory = INVENTORY.some(x => x[0] === page);
  if (inventory) inventoryPage = page;
  // own teams and the search come before the things they are made of; on a wide screen those are three items, up to 1100 px one
  const things = INVENTORY.map(([k, ic, n]) => { const a = tab(k, ic, T(n), mine[k].length, page === k); a.classList.add('wide-only'); return a; });
  const one = tab(inventoryPage, 'bag', T('Inventory'), null, inventory);
  one.classList.add('phone-only');
  $('nav').replaceChildren(
    tab('base', 'base', T('Base'), baseTeams?.length, page === 'base'),
    tab('own', 'team', T('My teams'), own.length, page === 'own' || page === 'edit'),
    tab('search', 'search', T('Search'), null, page === 'search'),
    h('i', {class: 'menu-line', 'aria-hidden': 'true'}), ...things, one);
  const old = localStorage.getItem('mine:copy');
  $('settings').replaceChildren(h('button', {type: 'button', 'aria-haspopup': 'true', 'aria-label': T('Settings'), onclick: e => openMenu(e.currentTarget, [
    T('Language'), {text: 'English', lang: 'en', now: lang === 'en', on: () => speak('en')}, {text: 'Русский', lang: 'ru', now: lang === 'ru', on: () => speak('ru')}, null,
    T('Theme'), ...[['dark', T('Dark')], ['light', T('Light')]].map(([k, n]) => ({text: n, now: light === (k === 'light'), on: () => { localStorage.setItem('theme', k); route(); }})), null,
    T('Your characters, weapons and artifacts'), {icon: 'upload', text: T('Import'), on: importMine}, ...hasMine() ? [{icon: 'download', text: T('Export'), note: old && T('there are changes'), on: exportMine}] : [], ...hasMine() || own.length ? [{icon: 'copy', text: T('Back up everything'), note: many(own.length, 'team', 'teams'), on: backUp}] : []])}, icon('gear'), h('span', {}, T('Settings')), icon('down'), old && h('i', {class: 'dot'})));
  drawLine();
  // on a phone the menu is wider than the screen
  const n = $('nav'), on = [...n.querySelectorAll('[aria-current]')].find(x => x.offsetWidth);
  if (on) n.scrollLeft = on.offsetLeft - n.offsetLeft - (n.clientWidth - on.offsetWidth) / 2;
}
const PAGES = ['base', 'characters', 'weapons', 'artifacts', 'own', 'edit', 'take', 'search'];
async function route() {
  const {path} = at(), t = ++turn, page = path[0] || 'base';
  if (!PAGES.includes(page)) { correct('#base'); readList(); return route(); }
  if (page === 'search' && path[1] && !['team', 'rotation'].includes(path[1])) { correct('#search'); return route(); }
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
  fitTabs();
  nameTab(windowAt()?.name());
  drawnPage = path.join('/') || 'base';
}
// in full on its own tab, by the sign in the header elsewhere: a redraw would interrupt typing there
let drawn = 0;
const onCalc = () => at().path[0] === 'base' && at().path[2] === 'analysis';
onCount = (end, now) => {
  if (end) baseTeams && call('/api/teams').then(v => { baseTeams = v; if (onCalc()) route(); else drawFrame(); }).catch(() => {});
  if (onCalc() && (end || now || performance.now() - drawn > 400)) { drawn = performance.now(); route(); }
};
addEventListener('hashchange', e => {
  // still loading: the start draws whatever the address says by then
  if (!meta) return;
  const old = new URL(e.oldURL).hash, w = windowAt();
  if (drawnPage === 'base' || drawnPage === 'own') listSpots[drawnPage] = scrollY;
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
  // drawing the page may have shown the section already: the scroll to the top must not undo it
  const to = landing, from = drawnPage || '', list = place(e.newURL) || 'base';
  const home = (from.startsWith(list + '/') || list === 'own' && from.startsWith('edit/')) && listSpots[list];
  route().then(() => { if (!back && place(e.oldURL) !== place(e.newURL)) scrollTo(0, home || 0); landing ||= to; land(); landPick(); });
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
