'use strict';
// Teams: their cards, the filters above the lists and the members of one team with gear and stats, laid out after
// Stellar Optimizer (docs/interface.md). Loaded after gear.js and uses pieces of base.js when called.

// ---------------------------------------------------------------------------------------------
// What a team gives

const RESONANCE = {pyro: 'ATK +25%', hydro: 'HP +25%', electro: 'reactions with Electro give energy', cryo: 'CRIT Rate +15% against Cryo or Frozen', anemo: 'moves faster, skill cooldown −5%', geo: 'shields +15%, damage under a shield +15%', dendro: 'EM +50, more after Dendro reactions'};
/** Resonances of a full team: [[element or '', text]]. */
function resonances(keys) {
  if (keys.length < 4) return [];
  const n = {};
  for (const k of keys) { const e = hero(k).element; n[e] = (n[e] || 0) + 1; }
  return Object.keys(n).length === 4 ? [['', T('all resistances +15%')]] : Object.keys(RESONANCE).filter(e => n[e] > 1).map(e => [e, T(RESONANCE[e])]);
}
const resonanceLine = (keys, full) => h('span', {class: 'resonance'}, resonances(keys).map(([e, text]) => h('span', {title: T('Resonance: {0}', text)}, e ? icon(e) : icon('team'), h('b', {}, e ? T(ELEMENT[e]) + ' ×2' : T('Four elements')), full && h('span', {class: 'dim'}, text))));

// ---------------------------------------------------------------------------------------------
// Members

const GOOD_OF = Object.fromEntries(Object.entries(GOOD_STAT).map(([good, k]) => [k, good])), HALF = .85; // an average roll in shares of the best one
/** The stats of a build in a team, the same way as `heroStats` counts real ones. */
function buildStats(x) {
  const s = HERO_STATS[inSquad(x.key)], v = {}, add = (k, n) => { v[k] = (v[k] || 0) + n; };
  if (!s) return null;
  const [l, cap] = x.level || [90, 90], phase = cap > 90 ? 6 : Math.max(0, CAPS.indexOf(cap)), base = i => s[i] * HERO_CURVES[s[i + 1]][Math.min(l, HERO_CURVES[0].length) - 1] + s[i + 2] * PHASE[phase], from = {hp: base(0), atk: base(3), def: base(6)};
  add('critRate_', 5);
  add('critDMG_', 50);
  add('enerRech_', 100);
  if (s[9]) add(s[9], s[10] * PHASE_OWN[phase] * (s[9] === 'eleMas' ? 1 : 100));
  if (x.weapon) { const [atk, own] = armStats({key: x.weapon, level: x.arm?.[0] ?? 90, ascension: x.arm ? CAPS.indexOf(x.arm[1]) : 6}); if (atk) from.atk += atk[1]; if (own) add(...own); }
  if (x.own) for (const [k, n] of Object.entries(x.own)) add(GOOD_OF[k], GOOD_OF[k].endsWith('_') ? n * 100 : n);
  else {
    for (const k of ['hp', 'atk', x.sands, x.goblet, x.circlet]) if (GOOD_OF[k]) add(GOOD_OF[k], mainValue({mainStatKey: GOOD_OF[k], rarity: 5, level: 20}));
    // every stat has two rolls to begin with
    meta.subs.forEach((k, i) => add(GOOD_OF[k], (2 + (x.free?.[i] || 0)) * HALF * ROLL[GOOD_OF[k]]));
  }
  for (const p of x.sets || []) if (SET_STATS[p.key]) add(...SET_STATS[p.key]);
  for (const k of ['hp', 'atk', 'def']) { v[k] = from[k] * (1 + (v[k + '_'] || 0) / 100) + (v[k] || 0); delete v[k + '_']; }
  return v;
}
const armTile = x => h('span', {class: 'tile r' + (weapon(x.weapon).rarity || arms[x.weapon]?.rarity || 3), title: `${weapon(x.weapon).name}, R${x.refine}`}, picture('weapons', x.weapon), h('b', {}, 'R' + x.refine));
const suitTile = p => h('span', {class: 'tile suit', title: `${p.count}× ${setName(p.key)}`}, picture('sets', p.key + '_flower') || picture('sets', p.key + '_circlet') || icon('flower'), h('b', {}, p.count));
/** A character in a team's card; the gear is shown if it is known. */
const memTile = x => h('span', {class: 'mem', style: tint(x.key)}, h('span', {class: 'mem-pic r' + (hero(x.key).rarity || 5)}, picture('heroes', twinKey(x.key)) || h('b', {class: 'letter'}, hero(x.key).name[0]), h('span', {class: 'mem-el'}, icon(hero(x.key).element)), x.cons != null && h('span', {class: 'cons'}, T('C{0}', x.cons))),
  x.cons != null && h('span', {class: 'mem-level'}, T('Lv.'), ' ', (x.level || [90])[0]), h('strong', {title: hero(x.key).name}, hero(x.key).name),
  x.weapon && h('span', {class: 'mem-gear'}, armTile(x), (x.sets || []).map(suitTile)), x.weapon && h('span', {class: 'mem-mains'}, [['Sands', x.sands], ['Goblet', x.goblet], ['Circlet', x.circlet]].map(([n, k]) => k && h('span', {title: `${T(n)}: ${stat(k)}`}, statIcon(k)))));
/** Four portraits in a row. */
const four = heroes => h('span', {class: 'four'}, heroes.map(memTile));

/** Which set is on which slot: the goblet is the piece that usually comes from elsewhere. */
function suitOf(x, slot) {
  const order = ['flower', 'plume', 'sands', 'circlet'], n = order.indexOf(slot), v = (x.sets || []).flatMap(p => Array(p.count).fill(p.key));
  return n < 0 ? null : v[n];
}
/** A member with everything they wear and what it adds up to. `more` goes to the right of the name. */
function memberCard(x, {href, more} = {}) {
  const k = inSquad(x.key), v = buildStats(x), main = {flower: 'hp', plume: 'atk', sands: x.sands, goblet: x.goblet, circlet: x.circlet}, free = meta.subs.map((s, i) => [s, x.free?.[i] || 0]).filter(y => y[1]);
  const slot = s => { const set = suitOf(x, s), m = GOOD_OF[main[s]]; return h('span', {class: 'pic piece ' + (set ? 'r5' : 'any'), title: [T(SLOT[s]), set ? setName(set) : T('any set'), !x.own && stat(main[s])].filter(Boolean).join(', ')}, set && picture('sets', `${set}_${s}`) || icon(s), !x.own && m && h('span', {class: 'chip-main'}, statIcon(main[s]), figure(m, mainValue({mainStatKey: m, rarity: 5, level: 20})))); };
  return h('section', {class: 'member', style: tint(x.key)},
    h('div', {class: 'member-top'}, picture('cards', twinKey(x.key)), picture('heroes', twinKey(x.key)), h('div', {}, h('h3', {}, icon(hero(k).element), href ? h('a', {href}, hero(k).name + twin(x.key), icon('next')) : hero(k).name + twin(x.key)), h('div', {class: 'tags'}, levelTag((x.level || [90])[0]), consBadge(x.cons), talentTag(x.talents))), more && h('div', {class: 'row member-more'}, more)),
    h('div', {class: 'wears'}, x.weapon ? h('div', {class: 'gear-card'}, armFace({key: x.weapon, level: x.arm?.[0] ?? 90, ascension: x.arm ? CAPS.indexOf(x.arm[1]) : 6, refinement: x.refine})) : h('div', {class: 'gear-none'}, icon(hero(k).weapon), T('not selected')), h('div', {class: 'five'}, Object.keys(SLOT).map(slot))),
    h('div', {class: 'member-line'}, h('span', {}, (x.sets || []).length ? x.sets.map((p, i) => [i > 0 && ' · ', h('b', {}, p.count + '× '), setName(p.key)]) : T('no set')), x.own ? h('span', {class: 'tag'}, T('Real artifacts')) : h('span', {class: 'free', title: T('Free rolls on top of two in every stat')}, free.map(([s, n]) => h('span', {class: tone(1 + n / 2.2), title: `${stat(s)}: +${n}`}, statIcon(s), '+' + n, s.endsWith('%') && h('small', {}, '%'))))),
    v ? sheet(v) : null);
}
const members = (heroes, opt = () => ({})) => h('div', {class: 'members'}, heroes.map(x => memberCard(x, opt(x))));

// ---------------------------------------------------------------------------------------------
// Lists of teams

const listState = (sort, up = false) => ({q: '', who: new Set(), el: new Set(), have: false, sort, up});
const baseList = listState('dps'), ownList = listState('time');
let rowView = localStorage.getItem('teams') === 'rows';
/** Does the team suit the filters? `name` is searched along with the characters. */
const teamFits = (v, keys, name = '') => v.q.toLowerCase().split(/[\s,]+/).filter(Boolean).every(w => `${name} ${keys.map(k => `${hero(k).name} ${hero(k).ru} ${hero(k).en}`).join(' ')}`.toLowerCase().split(/[\s('"«-]+/).some(n => n.startsWith(w))) && [...v.who].every(k => keys.map(inSquad).includes(k)) && [...v.el].every(e => keys.some(k => hero(k).element === e)) && (!v.have || keys.every(mineHero));
/** Filters over a list of teams: names, characters by their portraits, elements, mine only; the order and the view. */
function teamBar(v, teams, sorts, fill) {
  const n = {}, chips = h('div', {class: 'who-chips'});
  for (const keys of teams) for (const k of keys.map(inSquad)) n[k] = (n[k] || 0) + 1;
  for (const k of v.who) if (!n[k]) v.who.delete(k);
  const redraw = () => { draw(); fill(); }, known = Object.keys(n).sort((a, b) => hero(a).name.localeCompare(hero(b).name, lang));
  const button = h('button', {type: 'button', class: 'choose', 'aria-haspopup': 'true', onclick: e => openMenu(e.currentTarget, known.map(k => ({face: face(k, 'round'), text: hero(k).name, note: String(n[k]), now: v.who.has(k), on: () => { if (!v.who.delete(k)) v.who.add(k); redraw(); }})), {label: T('Characters in the team'), search: T('Name')})}, h('span', {}, icon('people'), h('span', {class: 'dim'}, T('Characters in the team'))), icon('down'));
  const draw = () => { chips.hidden = !v.who.size; chips.replaceChildren(...[...v.who].map(k => h('button', {type: 'button', class: 'who-chip', 'aria-label': T('Remove {0}', hero(k).name), onclick: () => { v.who.delete(k); redraw(); }}, face(k, 'round'), hero(k).name, icon('close')))); };
  draw();
  const have = mine.characters.length > 0 && h('button', {type: 'button', class: 'press', 'aria-pressed': String(v.have), title: T('Every character of the team is yours'), onclick: e => { v.have = !v.have; e.currentTarget.setAttribute('aria-pressed', String(v.have)); fill(); }}, icon('user'), T('I have everyone'));
  const looks = h('div', {class: 'joined', role: 'group', 'aria-label': T('View')}, [[false, 'cards', T('Cards')], [true, 'rows', T('Rows')]].map(([r, ic, name]) => tool(ic, name, e => { rowView = r; localStorage.setItem('teams', r ? 'rows' : 'cards'); for (const b of e.currentTarget.parentNode.children) b.setAttribute('aria-pressed', String(b === e.currentTarget)); fill(); }, {class: 'press', 'aria-pressed': String(rowView === r)})));
  const bar = listBar([searchField(T('Search teams'), v.q, q => { v.q = q; fill(); }), button, chips, elementToggles(v.el, fill), have], sorter(sorts, v, fill), () => { Object.assign(v, {q: '', who: new Set(), el: new Set(), have: false}); route(); }, looks);
  return bar;
}
/** A team in a list. `heroes` are builds or just keys, `foot` what stands below, `acts` its buttons. */
function teamCard({href, name, title, heroes, dps: n, foot, acts, cls = ''}) {
  const keys = heroes.map(x => x.key), got = keys.filter(mineHero).length, cover = h('a', {class: 'cover', href, 'aria-label': name}), score = n != null ? h('span', {class: 'score'}, h('b', {class: 'dps'}, int(n)), h('span', {class: 'dim'}, ' DPS')) : h('span', {class: 'dim'}, T('not calculated yet'));
  const have = mine.characters.length > 0 && h('span', {class: 'have ' + (got === keys.length ? 'good' : 'dim'), title: T('Characters you have')}, icon('user'), `${got}/${keys.length}`);
  if (rowView) return h('article', {class: 'team-row ' + cls}, cover, h('span', {class: 'faces'}, keys.map(k => face(k, 'round'))), h('span', {class: 'cut'}, h('b', {}, title || team(keys)), title && h('span', {class: 'dim small'}, ' ' + team(keys))), resonanceLine(keys), have, h('span', {class: 'dim small'}, foot), score, acts && h('span', {class: 'row acts'}, acts));
  return h('article', {class: 'card team ' + cls}, cover, title && h('h2', {class: 'cut'}, title), four(heroes), h('div', {class: 'row spread'}, score, h('span', {class: 'dim'}, foot)), h('div', {class: 'row spread team-foot'}, resonanceLine(keys), h('span', {class: 'row acts'}, have, acts)));
}
const teamList = list => h('div', {class: rowView ? 'team-rows' : 'teams'}, list);

// ---------------------------------------------------------------------------------------------
// The Base

function squadCard(s, b) {
  const gear = s.heroes.map(k => b.gear?.find(x => inSquad(x.key) === k) || {key: k}), at = levelKey(b.level);
  return teamCard({href: link('squad/' + s.id, {h: null, q: null, r: null, l: at}), name: team(s.heroes), heroes: gear, dps: b.mean, foot: [at && h('span', {title: levelName(at)}, levelName(at), ' · '), many(s.rotations, 'rotation', 'rotations')],
    acts: tool('copy', T('Copy to My teams'), guard(async () => { const d = await squad(s.id), c = d.calcs.filter(c => c.energy === b.energy && levelKey(c.level) === at).sort((x, y) => y.mean - x.mean)[0], r = d.rotations.find(r => r.id === c.rotation), rows = d.rotations.map(r => ({r, m: Math.max(0, ...d.calcs.filter(x => x.rotation === r.id && x.energy === c.energy && levelKey(x.level) === at).map(x => x.mean))})).sort((x, y) => y.m - x.m); await take({r, c, n: rows.findIndex(x => x.r === r) + 1}); }))});
}
function pageSquads() {
  const v = baseList, box = h('div', {class: 'groups'}), who = at().q.get('h');
  if (who) {
    // a link to a character's teams sets the filter and leaves the address
    Object.assign(v, listState(v.sort, v.up), {who: new Set(who.split(',').map(inSquad))});
    history.replaceState(null, '', link('squads', {h: null}));
  }
  const by = {dps: (a, b) => peak(a).mean - peak(b).mean, name: (a, b) => -team(a.heroes).localeCompare(team(b.heroes), lang), rotations: (a, b) => a.rotations - b.rotations};
  const fill = () => {
    const list = squads.filter(s => teamFits(v, s.heroes)).sort((a, b) => (v.up ? 1 : -1) * by[v.sort](a, b) || peak(b).mean - peak(a).mean), full = s => s.heroes.length === 4, usual = s => !levelKey(peak(s).level);
    const group = (name, v) => v.length > 0 && [name && h('h2', {}, name), teamList(v.map(s => squadCard(s, peak(s))))];
    box.replaceChildren(...[group('', list.filter(s => full(s) && usual(s))), group(T('Other constellations'), list.filter(s => full(s) && !usual(s))), group(T('Incomplete teams'), list.filter(s => !full(s)))].flat().filter(Boolean));
    if (!list.length) box.append(nothing(() => { Object.assign(v, listState(v.sort, v.up)); route(); }));
    bar.count(list.length, squads.length);
  };
  const bar = teamBar(v, squads.map(s => s.heroes), [['dps', 'DPS'], ['rotations', T('Rotations')], ['name', T('Name')]], fill);
  fill();
  return [pageHead(T('Team Base'), squads.length, h('span', {class: 'dim'}, T('Same conditions for every team, baseline constellations'))), bar.row, box];
}

// ---------------------------------------------------------------------------------------------
// My teams. Variants with the same characters form a stack: one card in the list, a switcher inside.

async function loadOwn() { own = (await call('/api/variants')).items.filter(x => x.mine); }
const edit = x => '#edit/' + encodeURIComponent(x.id);
const ownLink = x => `#own/${squadId(x.heroes)}/${encodeURIComponent(x.id)}`;
function stacks() {
  const m = new Map();
  for (const x of own) { const k = squadId(x.heroes); if (!m.has(k)) m.set(k, []); m.get(k).push(x); }
  return [...m].map(([id, v]) => ({id, v: v.sort((a, b) => (b.rating?.mean || 0) - (a.rating?.mean || 0) || b.time - a.time)}));
}
/** A copy under a new name; it opens at once. */
async function copyOwn(x) {
  const {id} = await call('/api/save', {id: null, name: x.name + T(', copy'), model: x.model, rating: x.rating});
  await loadOwn();
  go(ownLink({...x, id}));
  say(T('The copy is saved.'));
}
/** Deletes at once: the message offers to put it back. */
async function drop(x) {
  const draft = localStorage.getItem(draftKey(x.id));
  await call('/api/remove', {id: x.id});
  localStorage.removeItem(draftKey(x.id));
  await loadOwn();
  if (at().path.length > 1) go('#own'); else await route();
  say(T('Deleted: {0}', x.name), T('Undo'), guard(async () => {
    const {id} = await call('/api/save', {id: null, name: x.name, model: x.model, rating: x.rating});
    if (draft) localStorage.setItem(draftKey(id), draft);
    await loadOwn();
    await route();
  }));
}
function renameOwn(x) {
  const input = h('input', {maxlength: 120, value: x.name, 'aria-label': T('Team name')}), save = guard(async () => {
    const name = input.value.trim();
    if (!name) return;
    shut();
    await call('/api/save', {id: x.id, name, model: x.model, rating: x.rating});
    await loadOwn();
    await route();
  });
  input.addEventListener('keydown', e => { if (e.key === 'Enter') save(); });
  dialog(dialogHead(T('Team name')), input, h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: save}, T('Save'))));
  $('dialog').classList.add('slim');
  input.select();
}
const finished = x => x.model.circles.length > 0 && x.model.heroes.every(y => y.weapon);
const ownMenu = (x, button) => openMenu(button, [{icon: 'pencil', text: T('Rename'), on: () => renameOwn(x)}, {icon: 'copy', text: T('Duplicate'), on: guard(() => copyOwn(x))}, ...finished(x) ? [{icon: 'download', text: T('Copy config'), on: guard(() => copyText(x.model))}] : [], null, {icon: 'bin', text: T('Delete'), bad: true, on: guard(() => drop(x))}], {label: T('Actions')});
function pageOwn(id, variant) {
  const all = stacks(), s = all.find(x => x.id === id), create = h('a', {class: 'btn main', href: '#edit/new'}, icon('plus'), T('Build a team'));
  if (id === undefined || !s) {
    if (!all.length) return [pageHead(T('My teams'), 0, create), blank('team', T('No teams of your own yet'), T('Copy a team from the Base and change it however you like, or build one from scratch. Characters and weapons you do not own in the game are fine too.') + (site ? ' ' + T('Teams are saved in this browser only.') : ''), h('a', {class: 'btn main', href: '#squads'}, icon('base'), T('Open the Base')), h('a', {class: 'btn', href: '#edit/new'}, icon('plus'), T('Build from scratch')))];
    const v = ownList, box = h('div'), newest = s => Math.max(...s.v.map(x => x.time)), mean = s => s.v[0].rating?.mean || 0;
    const by = {time: (a, b) => newest(a) - newest(b), dps: (a, b) => mean(a) - mean(b), name: (a, b) => -a.v[0].name.localeCompare(b.v[0].name, lang)};
    const fill = () => {
      const list = all.filter(s => teamFits(v, s.v[0].heroes, s.v.map(x => x.name).join(' '))).sort((a, b) => (v.up ? 1 : -1) * by[v.sort](a, b) || newest(b) - newest(a));
      box.replaceChildren(list.length ? teamList(list.map(({id, v: [x, ...rest]}) => teamCard({cls: rest.length ? 'pile' : '', href: id ? '#own/' + id : edit(x), name: x.name, title: x.name, heroes: x.model.heroes, dps: x.rating?.mean ?? null, foot: [rest.length > 0 && many(rest.length + 1, 'variant', 'variants'), draftOf(x.id) && h('span', {class: 'warn'}, ' ', T('unsaved changes'))],
        acts: [h('a', {class: 'btn tool', href: edit(x), 'aria-label': T('Edit'), title: T('Edit')}, icon('pencil')), tool('dots', T('Actions'), e => ownMenu(x, e.currentTarget), {'aria-haspopup': 'true'})]}))) : nothing(() => { Object.assign(v, listState(v.sort, v.up)); route(); }));
      bar.count(list.length, all.length);
    };
    const bar = teamBar(v, all.map(s => s.v[0].heroes), [['time', T('Last changed')], ['dps', 'DPS'], ['name', T('Name')]], fill);
    fill();
    return [pageHead(T('My teams'), own.length, create), bar.row, box];
  }
  const x = s.v.find(y => y.id === decodeURIComponent(variant || '')) || s.v[0], shared = squads.find(y => y.id === id), full = finished(x);
  return [
    h('div', {class: 'page-head'}, h('div', {class: 'row named'}, h('a', {class: 'btn tool', href: '#own', 'aria-label': T('Back to My teams'), title: T('Back to My teams')}, icon('back')), h('h1', {}, x.name), tool('pencil', T('Rename'), () => renameOwn(x))),
      h('div', {class: 'row icons'}, !unfit(x.model) && act('search', T('Find a better rotation'), () => searchOwn(x)), full && act('download', T('Copy config'), guard(() => copyText(x.model))), act('copy', T('Duplicate'), guard(() => copyOwn(x))), act('bin', T('Delete'), guard(() => drop(x)), 'risky'), h('a', {class: 'btn main', href: edit(x)}, icon('pencil'), draftOf(x.id) ? T('Edit, unsaved changes') : T('Edit')))),
    s.v.length > 1 && h('nav', {class: 'tabs', 'aria-label': T('Team variants')}, s.v.map(y => h('a', {href: ownLink(y), 'aria-current': y === x && 'page'}, h('span', {}, y.name), y.rating && h('span', {class: 'num'}, int(y.rating.mean))))),
    shared && h('div', {class: 'shared'}, h('span', {}, h('b', {}, T('In the Base: ')), T('{0} for this team, up to {1} DPS', many(shared.rotations, 'rotation', 'rotations'), int(peak(shared).mean))), h('a', {class: 'btn', href: '#squad/' + id}, T('Open in the Base'))),
    h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h2', {}, T('Rotation'), h('span', {class: 'dim'}, x.dry && T(' energy ignored'), x.rating && x.rating.lag + '' !== '0,10' && ' ' + (x.rating.lag[1] ? T('delay {0}–{1} frames', ...x.rating.lag) : T('no input delay')))), x.rating && h('span', {}, h('b', {class: 'dps'}, int(x.rating.mean)), h('span', {class: 'dim num'}, ` ± ${int(x.rating.se)} DPS`))),
      full ? score(x.model, x.rating?.mean ?? null, null, x.rating?.lag) : empty(T('This team is not finished. Open Edit and add what is missing.'))),
    h('div', {class: 'row'}, h('h2', {}, T('Members')), resonanceLine(x.heroes, true)), members(x.model.heroes, wearsOwn),
  ];
}
/** On a member's card: a way to their window, if the character is owned. */
const wearsOwn = x => ({more: mineHero(x.key) && act('user', T('In my inventory'), () => ownHero(inSquad(x.key)))});
