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
  for (const k of keys) { const e = character(k).element; n[e] = (n[e] || 0) + 1; }
  return Object.keys(n).length === 4 ? [['', T('all resistances +15%')]] : Object.keys(RESONANCE).filter(e => n[e] > 1).map(e => [e, T(RESONANCE[e])]);
}
const resonanceLine = (keys, full) => h('span', {class: 'resonance'}, resonances(keys).map(([e, text]) => h('span', {title: T('Resonance: {0}', text)}, e ? icon(e) : icon('team'), h('b', {}, e ? T(ELEMENT[e]) + ' ×2' : T('Four elements')), full && h('span', {class: 'dim'}, text))));

// Upgrades that old characters got after their release, such as Hexerei of Klee. A build names those the character is without: `off: ['hexerei']`.
const holders = (m, u) => m.characters.filter(x => u.characters.includes(x.key)), has = (x, u) => !x.off?.includes(u.key);
function setUpgrade(x, u, on) {
  const off = (x.off || []).filter(k => k !== u.key).concat(on ? [] : u.key);
  if (off.length) x.off = off; else delete x.off;
}
/** A newcomer is without the upgrades that are turned off for the whole team. */
function joinUpgrades(x, m) {
  for (const u of meta.upgrades) { const v = holders(m, u); if (u.characters.includes(x.key) && v.length && !v.some(y => has(y, u))) setUpgrade(x, u, false); }
  return x;
}
/** One switch per upgrade that somebody on the team can have; it turns the upgrade on or off for all of them. */
const upgradeSwitches = m => meta.upgrades.map(u => ({u, v: holders(m, u)})).filter(x => x.v.length).map(({u, v}) => {
  const n = v.filter(x => has(x, u)).length, on = n === v.length;
  return h('button', {id: 'ed-up-' + u.key, type: 'button', class: 'press', 'aria-pressed': on ? 'true' : n ? 'mixed' : 'false', title: T('Counted with this upgrade: {0}. Turned off: {1}.', teamNames(v.filter(x => has(x, u)).map(x => x.key)) || T('nobody'), teamNames(v.filter(x => !has(x, u)).map(x => x.key)) || T('nobody')),
    onclick: () => change(m => { for (const x of holders(m, u)) setUpgrade(x, u, !on); })}, icon(on ? 'check' : 'close'), u[lang === 'ru' ? 'ru' : 'en'], !on && h('span', {class: 'dim'}, n ? T('{0} of {1}', n, v.length) : T('off')));
});

// ---------------------------------------------------------------------------------------------
// Members

const GOOD_OF = Object.fromEntries(Object.entries(GOOD_STAT).map(([good, k]) => [k, good])), HALF = .85; // an average roll in shares of the best one
/** The stats of a build in a team, the same way as `characterStats` counts real ones. */
function buildStats(x) {
  const s = CHARACTER_STATS[teamKey(x.key)], v = {}, add = (k, n) => { v[k] = (v[k] || 0) + n; };
  if (!s) return null;
  const [l, cap] = x.level || [90, 90], phase = cap > 90 ? 6 : Math.max(0, CAPS.indexOf(cap)), base = i => s[i] * CHARACTER_CURVES[s[i + 1]][Math.min(l, CHARACTER_CURVES[0].length) - 1] + s[i + 2] * PHASE[phase], from = {hp: base(0), atk: base(3), def: base(6)};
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
const armTile = (x, lead) => h(lead && arms[x.weapon] ? 'a' : 'span', {class: 'tile r' + (weapon(x.weapon).rarity || arms[x.weapon]?.rarity || 3), href: lead && arms[x.weapon] && weaponHref(x.weapon), 'aria-label': lead && `${weapon(x.weapon).name}, R${x.refine}`, title: `${weapon(x.weapon).name}, R${x.refine}`}, picture('weapons', x.weapon), h('b', {}, 'R' + x.refine));
const suitTile = p => h('span', {class: 'tile suit', title: `${p.count}× ${setName(p.key)}`}, picture('sets', p.key + '_flower') || picture('sets', p.key + '_circlet') || icon('flower'), h('b', {}, p.count));
/** A character in a team's card: a part of the common strip of portraits, and the gear below it if it is known. In a `mixed` team it is marked
    where the build comes from. The level is written only when it is not 90. */
const memTile = (x, to, mixed, gear) => {
  const c = character(x.key), from = mixed && KINDS[x.linked ? 'mine' : 'free'], level = (x.level || [90])[0];
  return h('span', {class: 'mem', style: tint(x.key)},
    h(to ? 'a' : 'span', {href: to?.(x.key), 'aria-label': to && c.name, class: 'mem-pic', title: c.name + (from ? '. ' + T(from[1]) : '')}, picture('characters', twinKey(x.key)) || h('b', {class: 'letter'}, c.name[0]), x.cons != null && level !== 90 && h('span', {class: 'mem-level'}, T('Lv.'), ' ', level),
      icon(c.element), h('strong', {}, from && icon(from[0]), h('span', {class: 'cut'}, c.name), x.cons != null && h('small', {}, T('C{0}', x.cons)))),
    x.weapon && h('span', {class: 'mem-gear'}, armTile(x, gear), (x.sets || []).map(suitTile)), x.weapon && h('span', {class: 'mem-mains'}, [['Sands', x.sands], ['Goblet', x.goblet], ['Circlet', x.circlet]].map(([n, k]) => k && h('span', {title: `${T(n)}: ${stat(k)}`}, statIcon(k)))));
};
/** Four portraits as one strip. */
const four = (characters, to, mixed, gear) => h('span', {class: 'four'}, characters.map(x => memTile(x, to, mixed, gear)));

/** Which set is on which slot: the goblet is the piece that usually comes from elsewhere. */
function suitOf(x, slot) {
  const order = ['flower', 'plume', 'sands', 'circlet'], n = order.indexOf(slot), v = (x.sets || []).flatMap(p => Array(p.count).fill(p.key));
  return n < 0 ? null : v[n];
}
/** A member with everything they wear and what it adds up to. `more` goes to the right of the name. */
function memberCard(x, {href, more, pieces, mark, armLink, press} = {}) {
  const k = teamKey(x.key), stand = standIns(x), v = buildStats(x), main = {flower: 'hp', plume: 'atk', sands: x.sands, goblet: x.goblet, circlet: x.circlet}, free = meta.subs.map((s, i) => [s, x.free?.[i] || 0]).filter(y => y[1]);
  const slot = s => { const real = pieces?.find(y => y.slotKey === s); if (real) return h('span', {class: 'pic piece r' + real.rarity, title: [T(SLOT[s]), suitName(real.setKey), stat(GOOD_STAT[real.mainStatKey])].join(', ')}, setPicture(real), h('span', {class: 'chip-level ' + tone(1 + real.level / 4)}, '+' + real.level), h('span', {class: 'chip-main'}, statIcon(GOOD_STAT[real.mainStatKey]), figure(real.mainStatKey, mainValue(real)))); const set = suitOf(x, s), m = GOOD_OF[main[s]]; return h('span', {class: 'pic piece ' + (set ? 'r5' : 'any'), title: [T(SLOT[s]), set ? setName(set) : T('any set'), !x.own && stat(main[s])].filter(Boolean).join(', ')}, set && picture('sets', `${set}_${s}`) || icon(s), !x.own && m && h('span', {class: 'chip-main'}, statIcon(main[s]), figure(m, mainValue({mainStatKey: m, rarity: 5, level: 20})))); };
  return h('section', {class: 'member', style: tint(x.key)},
    h('div', {class: 'member-top'}, picture('cards', twinKey(x.key)), picture('characters', twinKey(x.key)), h('div', {}, h('h3', {}, icon(character(k).element), href ? h('a', {href}, character(k).name + twin(x.key), icon('next')) : character(k).name + twin(x.key)), h('div', {class: 'tags'}, levelTag((x.level || [90])[0]), consBadge(x.cons), talentTag(x.talents))), more && h('div', {class: 'row member-more'}, more)),
    h('div', {class: 'wears'}, x.weapon ? h(armLink && arms[x.weapon] ? 'a' : 'div', {class: 'gear-card', href: armLink && arms[x.weapon] && weaponHref(x.weapon)}, press && h('button', {id: `ed-${x.key}-arm-press`, type: 'button', class: 'cover', 'aria-label': T('Change the weapon'), onclick: press}), armFace({key: x.weapon, level: x.arm?.[0] ?? 90, ascension: x.arm ? CAPS.indexOf(x.arm[1]) : 6, refinement: x.refine}), insteadOf(stand.weapon)) : h(press ? 'button' : 'div', {class: 'gear-none', type: press && 'button', onclick: press}, icon(character(k).weapon), T('not selected')), h('div', {class: 'five'}, Object.keys(SLOT).map(slot))),
    stand.cons && h('p', {class: 'dim small stand-in'}, T('C{0}', x.cons) + ', ' + stand.cons),
    h('div', {class: 'member-line'}, h('span', {}, (x.sets || []).length ? x.sets.map((p, i) => [i > 0 && ' · ', h('b', {}, p.count + '× '), setName(p.key)]) : T('no set')), mark, !x.linked && (x.own ? !mark && h('span', {class: 'tag'}, T('Real artifacts')) : h('span', {class: 'free', title: T('Free rolls on top of two in every stat')}, free.map(([s, n]) => h('span', {class: tone(1 + n / 2.2), title: `${stat(s)}: +${n}`}, statIcon(s), '+' + n, s.endsWith('%') && h('small', {}, '%')))))),
    v ? sheet(v) : null);
}
const members = (characters, opt = () => ({})) => h('div', {class: 'members desk-members'}, characters.map(x => memberCard(x, opt(x))));

/** Under the number of a team: who is counted with something else than their own, in the words of the team itself. */
function standInLines(characters) {
  return characters.flatMap(x => { const s = standIns(x); return [s.weapon && T('instead of your {0}', s.weapon), s.cons && T('C{0}', x.cons) + ', ' + s.cons].filter(Boolean).map(text => h('span', {class: 'row tight dim small stand-in'}, face(x.key, 'round'), text)); });
}

// ---------------------------------------------------------------------------------------------
// Lists of teams

const listState = (sort, up = false) => ({q: '', who: new Set(), el: new Set(), have: false, sort, up});
const baseList = listState('dps'), ownList = listState('time');
let rowView = localStorage.getItem('teams') === 'rows';
/** Does the team suit the filters? `name` is searched along with the characters. */
const teamFits = (v, keys, name = '') => v.q.toLowerCase().split(/[\s,]+/).filter(Boolean).every(w => `${name} ${keys.map(k => `${character(k).name} ${character(k).ru} ${character(k).en}`).join(' ')}`.toLowerCase().split(/[\s('"«-]+/).some(n => n.startsWith(w))) && [...v.who].every(k => keys.map(teamKey).includes(k)) && [...v.el].every(e => keys.some(k => character(k).element === e)) && (!v.have || keys.every(mineCharacter));
/** Filters over a list of teams: names, characters by their portraits, elements, mine only; the order and the view. */
function teamBar(v, teams, sorts, fill) {
  const n = {}, chips = h('div', {class: 'who-chips'});
  for (const keys of teams) for (const k of keys.map(teamKey)) n[k] = (n[k] || 0) + 1;
  for (const k of v.who) if (!n[k]) v.who.delete(k);
  const redraw = () => { draw(); fill(); }, known = Object.keys(n).sort((a, b) => newer(a, b));
  const button = h('button', {type: 'button', class: 'choose', 'aria-haspopup': 'true', onclick: () => tilePick({title: T('Characters in the team'), search: T('Name'), list: known.map(k => ({...characterOption(k), note: String(n[k]), now: v.who.has(k)})), on: k => { if (!v.who.delete(k)) v.who.add(k); redraw(); }})}, h('span', {}, icon('people'), h('span', {class: 'dim'}, T('Characters in the team'))), icon('down'));
  const draw = () => { chips.hidden = !v.who.size; chips.replaceChildren(...[...v.who].map(k => h('button', {type: 'button', class: 'who-chip', 'aria-label': T('Remove {0}', character(k).name), onclick: () => { v.who.delete(k); redraw(); }}, face(k, 'round'), character(k).name, icon('close')))); };
  draw();
  const have = mine.characters.length > 0 && h('button', {type: 'button', class: 'press', 'aria-pressed': String(v.have), title: T('Every character of the team is yours'), onclick: e => { v.have = !v.have; e.currentTarget.setAttribute('aria-pressed', String(v.have)); fill(); }}, icon('user'), T('I have everyone'));
  const looks = h('div', {class: 'joined', role: 'group', 'aria-label': T('View')}, [[false, 'cards', T('Cards')], [true, 'rows', T('Rows')]].map(([r, ic, name]) => tool(ic, name, e => { rowView = r; localStorage.setItem('teams', r ? 'rows' : 'cards'); for (const b of e.currentTarget.parentNode.children) b.setAttribute('aria-pressed', String(b === e.currentTarget)); fill(); }, {class: 'press', 'aria-pressed': String(rowView === r)})));
  const bar = listBar([searchField(T('Search teams'), v.q, q => { v.q = q; fill(); }), button, chips, elementToggles(v.el, fill), have], sorter(sorts, v, fill), () => { Object.assign(v, {q: '', who: new Set(), el: new Set(), have: false}); route(); }, looks);
  bar.row.classList.add('team-bar');
  return bar;
}
/** A team in a list. `characters` are builds or just keys, `foot` what stands below, `acts` its buttons,
    `to` gives the address of a character in the team, for the portraits. */
function teamCard({href, to, gear: lead, name, title, characters, dps: n, pending, old, mixed, under, foot, acts, cls = ''}) {
  const keys = characters.map(x => x.key), got = keys.filter(mineCharacter).length, cover = h('a', {class: 'cover', href, 'aria-label': name}), score = pending ? h('span', {class: 'dim', role: 'status'}, T('Calculating…')) : n != null ? h('span', {class: 'score', title: old && T('The inventory has changed since. Open the team to calculate it again.')}, h('b', {class: 'dps' + (old ? ' old' : '')}, int(n)), h('span', {class: 'dim'}, ' DPS')) : h('span', {class: 'dim'}, T('not calculated yet'));
  const have = mine.characters.length > 0 && h('span', {class: 'have ' + (got === keys.length ? 'good' : 'dim'), title: T('Characters you have')}, icon('user'), `${got}/${keys.length}`);
  if (rowView) return h('article', {class: 'team-row ' + cls}, cover, h('span', {class: 'faces'}, keys.map(k => to ? h('a', {href: to(k), 'aria-label': character(k).name, title: character(k).name}, face(k, 'round')) : face(k, 'round'))), h('span', {class: 'cut'}, h('b', {}, title || teamNames(keys)), title && h('span', {class: 'dim small'}, ' ' + teamNames(keys))), resonanceLine(keys), have, h('span', {class: 'dim small'}, foot, under), score, acts && h('span', {class: 'row acts'}, acts));
  return h('article', {class: 'card team ' + cls}, cover, title && h('h2', {class: 'cut'}, title), four(characters, to, mixed, lead), h('div', {class: 'row spread'}, score, h('span', {class: 'dim'}, foot)), under, h('div', {class: 'row spread team-foot'}, resonanceLine(keys), h('span', {class: 'row acts'}, have, acts)));
}
const teamList = list => h('div', {class: rowView ? 'team-rows' : 'teams'}, list);

// ---------------------------------------------------------------------------------------------
// The Base

function baseTeamCard(s, b) {
  const gear = s.characters.map(k => b.gear?.find(x => teamKey(x.key) === k) || {key: k}), at = levelKey(b.level);
  // the card is the team: its portraits lead to the character in it
  const address = k => '#base/' + s.id + (k ? '/' + teamKey(k) : '') + (at ? '?' + new URLSearchParams({l: at}) : '');
  return teamCard({href: address(), name: teamNames(s.characters), characters: gear, to: address, gear: true, dps: b.mean, foot: [at && h('span', {title: levelName(at)}, levelName(at), ' · '), many(s.rotations, 'rotation', 'rotations')],
    acts: tool('copy', T('Copy to My teams'), guard(async () => { const d = await baseTeam(s.id), c = d.calcs.filter(c => c.energy === b.energy && levelKey(c.level) === at).sort((x, y) => y.mean - x.mean)[0], r = d.rotations.find(r => r.id === c.rotation), rows = d.rotations.map(r => ({r, m: Math.max(0, ...d.calcs.filter(x => x.rotation === r.id && x.energy === c.energy && levelKey(x.level) === at).map(x => x.mean))})).sort((x, y) => y.m - x.m); await take({r, c, n: rows.findIndex(x => x.r === r) + 1}); }))});
}
function pageTeams() {
  const v = baseList, box = h('div', {class: 'groups'});
  const by = {dps: (a, b) => peak(a).mean - peak(b).mean, name: (a, b) => -teamNames(a.characters).localeCompare(teamNames(b.characters), lang), rotations: (a, b) => a.rotations - b.rotations};
  const fill = () => {
    const list = baseTeams.filter(s => teamFits(v, s.characters)).sort((a, b) => (v.up ? 1 : -1) * by[v.sort](a, b) || peak(b).mean - peak(a).mean), full = s => s.characters.length === 4, usual = s => !levelKey(peak(s).level);
    const group = (name, v) => v.length > 0 && [name && h('h2', {}, name), teamList(v.map(s => baseTeamCard(s, peak(s))))];
    box.replaceChildren(...[group('', list.filter(s => full(s) && usual(s))), group(T('Other constellations'), list.filter(s => full(s) && !usual(s))), group(T('Incomplete teams'), list.filter(s => !full(s)))].flat().filter(Boolean));
    if (!list.length) box.append(nothing(() => { Object.assign(v, listState(v.sort, v.up)); route(); }));
    bar.count(list.length, baseTeams.length);
    keepList();
  };
  const bar = teamBar(v, baseTeams.map(s => s.characters), [['dps', 'DPS'], ['rotations', T('Rotations')], ['name', T('Name')]], fill);
  const head = pageHead(T('Team Base'), baseTeams.length, h('span', {class: 'dim'}, T('Same conditions for every team, baseline constellations')));
  // on a phone there is room for the order and the view beside the title
  const order = bar.row.querySelector('.order'), end = order.parentNode, phone = matchMedia('(max-width:640px)'), place = () => (phone.matches ? head : end).append(order);
  head.classList.add('base-head');
  place();
  phone.addEventListener('change', place);
  addEventListener('hashchange', () => phone.removeEventListener('change', place), {once: true});
  fill();
  return [head, bar.row, box];
}

// ---------------------------------------------------------------------------------------------
// My teams. Variants with the same characters form a stack: one card in the list, a switcher inside.

async function loadOwn() { own = settleOwn((await call('/api/variants')).items.filter(x => x.mine)); }
function stacks(list = own) {
  const m = new Map();
  for (const x of list) { const k = teamId(x.characters); if (!m.has(k)) m.set(k, []); m.get(k).push(x); }
  return [...m].map(([id, v]) => ({id, v: v.sort((a, b) => (b.rating?.mean || 0) - (a.rating?.mean || 0) || b.time - a.time)}));
}
/** A new team begins with choosing the characters. */
function buildTeam() {
  addEventListener('hashchange', () => setTimeout(() => { if (ed?.id === 'new' && at().path[0] === 'edit' && !ed.model.characters.length) chooseTeam(); }), {once: true});
  go('#edit/new');
}
/** A copy under a new name; it opens at once. A `free` one is theoretical, to try what is not in the inventory. */
async function copyOwn(x, free) {
  const y = free ? current(x) : x, model = free ? {...y.model, characters: bareModel(y.model).characters.map(z => ({...z, linked: false}))} : x.model;
  const {id} = await call('/api/save', {id: null, name: x.name + (free ? T(', theory') : T(', copy')), model, rating: y.old ? null : x.rating});
  putNote(id, notes()[x.id]);
  await loadOwn();
  go(deskLink(id));
  say(T('The copy is saved.'));
}
/** Teams deleted in this visit: the history still has their addresses. */
const deleted = new Set();
/** Deletes at once: the message offers to put it back. */
async function drop(x) {
  if (ed?.id === x.id) ed = null;
  await writing;
  const note = notes()[x.id];
  await call('/api/remove', {id: x.id});
  deleted.add(x.id);
  for (const run of asking) if (run.e.id === x.id) stopAsking(run);
  dropPick(x.id);
  const found = moveAnswers(x.id);
  putNote(x.id, '');
  localStorage.removeItem(draftKey(x.id));
  await loadOwn();
  // the list takes the place of the deleted team in the history
  if (at().path.length > 1) location.replace(listHref('own')); else await route();
  say(T('Deleted: {0}', x.name), T('Undo'), guard(async () => {
    const {id} = await call('/api/save', {id: null, name: x.name, model: x.model, rating: x.rating});
    putNote(id, note);
    answers.set(id, found);
    keepAnswers(id);
    await loadOwn();
    await route();
  }));
}
function renameOwn(x) {
  askName(T('Team name'), x.name, 120, async name => {
    if (ed?.id === x.id) ed = null;
    await call('/api/save', {id: x.id, name, model: x.model, rating: x.rating});
    await loadOwn();
    await route();
  });
}
/** A small window for a new name. */
function askName(title, now, most, on) {
  const input = h('input', {maxlength: most, value: now, 'aria-label': title}), save = guard(async () => {
    const name = input.value.trim();
    if (!name) return;
    shut();
    await on(name);
  });
  input.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); save(); } });
  dialog(dialogHead(title), input, h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: save}, T('Save'))));
  $('dialog').classList.add('slim');
  input.select();
}
/** The open team was changed and its new number is not here yet. */
const beingCounted = x => ed?.id === x.id && !ed.error && !trouble(ed.model) && !fresh(ed) && (ed.unsaved || !x.rating);
let redrawOwn = () => {};
const finished = x => x.model.rounds.length > 0 && x.model.characters.every(y => y.weapon);
const ownMenu = (x, button) => openMenu(button, [{icon: 'pencil', text: T('Rename'), on: () => renameOwn(x)}, {icon: 'copy', text: T('Duplicate'), on: guard(() => copyOwn(x))}, ...kindOf(x.model) !== 'free' ? [{icon: 'pencil', text: T('Copy as theoretical'), on: guard(() => copyOwn(x, true))}] : [], null, ...shareItems(x), null, {icon: 'bin', text: T('Delete'), bad: true, on: guard(() => drop(x))}], {label: T('Actions')});
function pageOwn(id, variant) {
  if (id !== undefined && !stacks().some(x => x.id === id)) correct(listHref('own'));
  const all = stacks(), s = all.find(x => x.id === id), create = [own.length > 1 && act('rows', T('Compare'), () => compareDialog([])), act('download', T('Import a team'), importTeam), hasMine() && act('search', T('Strongest team'), () => go('#search/team')), act('plus', T('Build a team'), buildTeam, 'main')];
  if (id === undefined || !s) {
    const head = pageHead(T('My teams'), own.length, ...create);
    head.classList.add('own-head');
    if (!all.length) return [head, blank('team', T('No teams of your own yet'), T('Copy a team from the Base and change it however you like, or build one from scratch. Characters and weapons you do not own in the game are fine too.') + (site ? ' ' + T('Teams are saved in this browser only.') : ''), h('a', {class: 'btn main', href: '#base'}, icon('base'), T('Open the Base')), act('plus', T('Build from scratch'), buildTeam))];
    const v = ownList, box = h('div', {class: 'groups'}), newest = s => Math.max(...s.v.map(x => x.time)), mean = s => s.v[0].rating?.mean || 0;
    const by = {time: (a, b) => newest(a) - newest(b), dps: (a, b) => mean(a) - mean(b), name: (a, b) => -a.v[0].name.localeCompare(b.v[0].name, lang)};
    // variants of different kinds on the same characters are a pile in each group
    let kinds;
    const fill = () => {
      kinds = Object.keys(KINDS).flatMap(kind => stacks(own.filter(x => kindOf(x.model) === kind)).map(s => ({...s, kind})));
      const list = kinds.filter(s => teamFits(v, s.v[0].characters, s.v.map(x => x.name).join(' '))).sort((a, b) => (v.up ? 1 : -1) * by[v.sort](a, b) || newest(b) - newest(a));
      const card = ({v: [y, ...rest]}) => { const x = current(y); return teamCard({under: standInLines(x.model.characters), cls: rest.length ? 'pile' : '', href: deskLink(x.id), to: k => deskLink(x.id, k), name: x.name, title: x.name, characters: x.model.characters, dps: x.rating?.mean ?? null, pending: beingCounted(x), old: x.old, mixed: kindOf(x.model) === 'mixed', foot: [notes()[x.id] && h('span', {class: 'cut note-line', title: notes()[x.id]}, notes()[x.id]), notes()[x.id] && rest.length > 0 && ' · ', rest.length > 0 && many(rest.length + 1, 'variant', 'variants'), x.model.rotations && (rest.length > 0 || notes()[x.id]) && ' · ', x.model.rotations && many(x.model.rotations.length, 'rotation', 'rotations')],
        acts: [tool('dots', T('Actions'), e => ownMenu(x, e.currentTarget), {'aria-haspopup': 'true'})]}); };
      box.replaceChildren(...list.length ? Object.entries(KINDS).flatMap(([kind, [ic, name, about]]) => { const some = list.filter(s => s.kind === kind); return some.length ? [hasMine() || kinds.some(s => s.kind !== 'free') ? h('h2', {class: 'row', title: T(about)}, icon(ic), T(name), h('span', {class: 'dim num'}, String(some.length))) : null, teamList(some.map(card))] : []; }).filter(Boolean) : [nothing(() => { Object.assign(v, listState(v.sort, v.up)); route(); })]);
      bar.count(list.length, kinds.length);
      keepList();
    };
    const bar = teamBar(v, all.map(s => s.v[0].characters), [['time', T('Last changed')], ['dps', 'DPS'], ['name', T('Name')]], fill);
    fill();
    redrawOwn = () => { if (box.isConnected) fill(); };
    return [head, bar.row, box];
  }
  // an address of before: the team's page is a workbench now
  const x = s.v.find(y => y.id === variant) || s.v[0];
  history.replaceState(null, '', deskLink(x.id));
  return pageEdit(x.id);
}
/** On a member's card inside a team: the way to the character's own page. */
const characterLink = k => h('a', {class: 'btn tool', href: characterHref(k), 'aria-label': T('Character page'), title: T('Character page')}, icon('user'));
const wearsOwn = x => ({more: characterLink(x.key)});
