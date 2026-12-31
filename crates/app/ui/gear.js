'use strict';
// The window of an owned character with their gear, choosing another piece, the artifact editor and actions on many things
// at once, laid out after Stellar Optimizer (docs/interface.md). Loaded after lists.js and uses pieces of base.js when called.

// ---------------------------------------------------------------------------------------------
// Stats

/** Share of the ascension's base stats and of its own stat after every phase. */
const PHASE = [0, 38, 65, 101, 128, 155, 182].map(n => n / 182), PHASE_OWN = [0, 0, .25, .5, .5, .75, 1];
/** What the game shows on the character's page: {GOOD name: value}, without weapon passives and four-piece bonuses. */
function characterStats(k, worn = wornBy('artifacts', k), arm = wornBy('weapons', k)[0]) {
  const c = mineCharacter(k), s = CHARACTER_STATS[teamKey(k)], v = {};
  if (!c || !s) return null;
  const add = (key, n) => { v[key] = (v[key] || 0) + n; }, l = Math.min(c.level, CHARACTER_CURVES[0].length) - 1, phase = Math.max(0, Math.min(6, c.ascension ?? CAPS.findIndex(x => x >= c.level)));
  const base = i => s[i] * CHARACTER_CURVES[s[i + 1]][l] + s[i + 2] * PHASE[phase], from = {hp: base(0), atk: base(3), def: base(6)};
  add('critRate_', 5);
  add('critDMG_', 50);
  add('enerRech_', 100);
  if (s[9]) add(s[9], s[10] * PHASE_OWN[phase] * (s[9] === 'eleMas' ? 1 : 100));
  if (arm) { const [atk, own] = armStats(arm); if (atk) from.atk += atk[1]; if (own) add(...own); }
  const n = {};
  for (const x of worn) { add(x.mainStatKey, mainValue(x)); for (const y of x.substats) if (y.key) add(y.key, y.value); n[low(x.setKey)] = (n[low(x.setKey)] || 0) + 1; }
  for (const [set, count] of Object.entries(n)) if (count > 1 && SET_STATS[set]) add(...SET_STATS[set]);
  for (const x of ['hp', 'atk', 'def']) { v[x] = from[x] * (1 + (v[x + '_'] || 0) / 100) + (v[x] || 0); delete v[x + '_']; }
  return v;
}
const SHEET = ['hp', 'atk', 'def', 'eleMas', 'critRate_', 'critDMG_', 'enerRech_'], DAMAGE = Object.keys(GOOD_STAT).filter(k => k.endsWith('_dmg_'));
/** The lines worth showing: the usual seven, then the damage and healing bonuses there are. */
const sheetOf = v => [...SHEET, ...[...DAMAGE, 'heal_'].filter(k => v[k])];
const statName = k => stat(GOOD_STAT[k]).replace(/%$/, '');
const sheet = v => h('dl', {class: 'sheet'}, sheetOf(v).map(k => h('div', {}, h('dt', {}, statIcon(GOOD_STAT[k]), statName(k)), h('dd', {class: 'num'}, figure(k, v[k] || 0)))));
/** What changes from `a` to `b`: the largest differences, measured in artifact rolls. */
function changes(a, b, most = 5) {
  const roll = k => k === 'hp' ? 900 : k === 'atk' ? 60 : k === 'def' ? 55 : ROLL[k] || 6;
  const list = [...new Set([...sheetOf(a), ...sheetOf(b)])].map(k => [k, (b[k] || 0) - (a[k] || 0)]).filter(([k, d]) => Math.abs(d) >= (k.endsWith('_') ? .05 : .5)), some = [...list].sort((x, y) => Math.abs(y[1]) / roll(y[0]) - Math.abs(x[1]) / roll(x[0])).slice(0, most);
  return h('div', {class: 'changes'}, list.filter(x => some.includes(x)).map(([k, d]) => h('span', {class: d > 0 ? 'more' : 'less', title: statName(k)}, statIcon(GOOD_STAT[k]), (d > 0 ? '+' : '−') + figure(k, Math.abs(d)))));
}

// ---------------------------------------------------------------------------------------------
// Pieces

/** A number field with the cap beside it and the usual levels in a list. Changes `x` and calls `on`. */
function levelField(x, max, on) {
  const input = h('input', {type: 'number', min: 1, max, value: x.level, 'data-f': 'level', 'aria-label': T('Level'), onchange: () => {
    const l = Math.max(1, Math.min(max, Math.round(+input.value) || x.level)), a = CAPS.findIndex(c => c >= l), now = x.ascension;
    if (now == null || (CAPS[now] ?? 90) < l || now > 0 && CAPS[now - 1] > l) x.ascension = a < 0 ? 6 : a;
    x.level = l;
    draw();
    on();
  }}), cap = h('span', {class: 'dim num'});
  const draw = () => { input.value = x.level; cap.textContent = '/ ' + levelOf(x)[1]; };
  draw();
  const usual = [...max > 90 ? [[100, 6], [95, 6]] : [], ...[...LEVELS].reverse().filter(([l, a]) => l <= max && CAPS[a] <= max)];
  return h('div', {class: 'joined level-field'}, h('label', {}, h('span', {class: 'dim small'}, T('Level')), input, cap), tool('down', T('Usual levels'), e => openMenu(e.currentTarget, usual.map(([level, ascension]) => ({text: level > 90 ? String(level) : `${level} / ${CAPS[ascension]}`, now: x.level === level && x.ascension === ascension, on: () => { Object.assign(x, {level, ascension}); draw(); on(); }})), {label: T('Usual levels')})));
}
/** One of a few: buttons in a row. `list` is [[value, text]]. */
const steps = (label, list, now, on, f = '') => h('div', {class: 'steps', role: 'group', 'aria-label': label}, list.map(([v, t]) => h('button', {type: 'button', 'data-f': f + v, 'aria-pressed': String(v === now), onclick: e => { for (const b of e.currentTarget.parentNode.children) b.setAttribute('aria-pressed', String(b === e.currentTarget)); on(v); }}, t)));
const suitName = k => suits[low(k)]?.name || k;
const suitFace = k => h('span', {class: 'tile small-tile'}, picture('sets', k + '_flower') || picture('sets', k + '_circlet'));
/** An artifact card; `more` goes below the set's name. */
function pieceCard(i, {count, done, open, more, cls = ''}) {
  const x = mine.artifacts[i], some = worth(x, count?.size ? count : null);
  return h('article', {class: 'gear-card ' + cls}, open && h('button', {type: 'button', class: 'cover', 'aria-label': open.name, onclick: open.on}), pieceFace(x, count), done && lockButton('artifacts', i, done),
    h('div', {class: 'gear-set'}, h('span', {}, suitName(x.setKey)), critOf(x) > 0 && h('small', {class: 'dim num', title: T('CRIT value: twice CRIT Rate plus CRIT DMG')}, 'CV ' + point(critOf(x).toFixed(1))), h('b', {class: 'worth ' + tone(some / .9 - 4), title: T('Roll value: the sum of all substat rolls, 100% is one best roll')}, percent(some))),
    more);
}
/** Who has it now, in words only: in a list for choosing the whole card is the button. */
const holder = (x, k) => h('div', {class: 'gear-bar still'}, h('span', {class: 'who-wears'}, x.location ? [face(whose(x), 'round'), h('span', {}, character(whose(x)).name)] : [h('span', {class: 'badge-icon'}, icon('bag')), h('span', {class: 'dim'}, T('Inventory'))]), x.location && whose(x) === teamKey(k) && h('b', {class: 'tag now'}, T('Now')));
const goodName = k => wearer(mineCharacter(k)?.key ?? k) === 'traveler' ? 'Traveler' : mineCharacter(k)?.key ?? k;

// ---------------------------------------------------------------------------------------------
// The character's window

const favs = new Set((() => { try { return JSON.parse(localStorage.getItem('fav')) || []; } catch { return []; } })());
const favButton = (k, done) => tool(favs.has(k) ? 'heart' : 'heartless', favs.has(k) ? T('Not a favorite any more') : T('Favorite: first in lists'), () => { if (!favs.delete(k)) favs.add(k); localStorage.setItem('fav', JSON.stringify([...favs])); done(); }, {class: 'fav', 'aria-pressed': String(favs.has(k)), 'data-f': 'fav'});
/** Redraws the window if it is still about this character; the page behind follows when it closes. */
const characterDone = k => () => { if ($('dialog')?.open) { behind = true; if ($('dialog').about === k) ownCharacter(k); } else route(); };
const newCharacter = k => ({key: character(k).en.replace(/[^A-Za-z0-9 ]/g, '').split(' ').map(w => w && w[0].toUpperCase() + w.slice(1)).join('').replace(/^Traveler.*/, 'Traveler' + (ELEMENT[character(k).element] || '')), level: 90, ascension: 6, constellation: 0, talent: {auto: 1, skill: 1, burst: 1}});
const TALENTS = {auto: 'Normal attacks', skill: 'Elemental Skill', burst: 'Elemental Burst'};

/** Everything about one character: level, constellation and talents, gear, stats and teams. */
function ownCharacter(k) {
  const x = character(k), c = mineCharacter(k), done = characterDone(k), open = $('dialog')?.open && $('dialog').about === k, focus = open && document.activeElement?.dataset.f, top = open ? $('dialog').scrollTop : 0;
  const put = (f, text) => putMine(m => f(m.characters.find(y => low(y.key) === low(c.key)), m), done, text);
  const inBase = baseTeams.filter(s => s.characters.includes(k)).sort((a, b) => peak(b).mean - peak(a).mean), mineToo = own.filter(y => y.characters.map(teamKey).includes(k)), playable = meta.characters.some(y => teamKey(y.key) === k);
  const line = (characters, href, name, n) => h('a', {class: 'team-line', href}, h('span', {class: 'faces'}, characters.map(y => face(y, 'round'))), h('span', {class: 'cut'}, name), n != null && h('b', {class: 'num'}, int(n)));
  const teams = h('section', {class: 'stack'}, h('div', {class: 'row spread'}, h('h3', {}, T('Teams'), h('span', {class: 'dim num'}, ' ' + (inBase.length + mineToo.length))), h('div', {class: 'row'}, inBase.length > 4 && h('a', {class: 'btn quiet', href: '#base?c=' + k}, T('All in the Base: {0}', inBase.length)), playable && geared(k) && act('search', T('Strongest team'), () => { shut(); go(huntLink({who: [k], main: null, level: FROM_LEVEL[0]})); }), playable && act('plus', T('New team'), () => newTeam(k)))),
    inBase.length + mineToo.length ? h('div', {class: 'team-lines'}, mineToo.slice(0, 4).map(y => line(y.characters, deskLink(y.id), y.name, y.rating?.mean)), inBase.slice(0, 4).map(s => line(s.characters, '#base/' + s.id, T('Base'), peak(s).mean))) : empty(playable ? T('In no team yet.') : T('The simulator does not know this character yet, so there are no teams.')));
  const art = h('div', {class: 'character-art', style: tint(k)}, cardPicture(k), picture('characters', twinKey(k)) || h('b', {class: 'letter'}, x.name[0]));
  const head = h('div', {class: 'dialog-head'}, h('div', {class: 'row'}, h('h2', {class: 'character-name', style: tint(k)}, icon(x.element), x.name), stars(x.rarity), favButton(k, done)),
    h('div', {class: 'row'}, c && act('image', T('Build card'), () => { mineCardOf(k); $('dialog').back = () => ownCharacter(k); }), c && act('bin', T('Delete'), () => { shut(); putMine(m => { for (const p of ['weapons', 'artifacts']) for (const y of m[p]) if (y.location && wearer(y.location) === wearer(k)) y.location = ''; m.characters = m.characters.filter(y => low(y.key) !== low(c.key)); }, route, T('Deleted: {0}', x.name)); }, 'risky'), tool('close', T('Close'), shut)));
  if (!c) dialog(head, h('div', {class: 'character-window'}, art, h('div', {class: 'stack'}, empty(T('Not among your characters. Add them to keep their gear and stats here; the Base and your teams work without it.')), h('div', {class: 'row'}, act('plus', T('I have this character'), () => putMine(m => m.characters.push(newCharacter(k)), done), 'main')), teams)));
  else {
    const w = mine.weapons.findIndex(y => y.location && wearer(y.location) === wearer(k)), at = Object.keys(SLOT).map(s => [s, mine.artifacts.findIndex(y => y.slotKey === s && y.location && wearer(y.location) === wearer(k))]), worn = at.some(y => y[1] >= 0), v = characterStats(k);
    const change = on => h('div', {class: 'gear-bar'}, act('swap', T('Change'), on, 'quiet')), back = () => ownCharacter(k), nowhere = (ic, name, on) => h('button', {type: 'button', class: 'gear-none', onclick: on}, icon(ic), h('span', {}, name));
    const copy = {...c}, talent = c.talent, names = CHARACTER_TALENTS[k] || [];
    dialog(head, h('div', {class: 'character-window'},
      h('div', {class: 'stack'}, art, levelField(copy, 100, () => put(y => { y.level = copy.level; y.ascension = copy.ascension; })), h('h3', {}, T('Constellation')), steps(T('Constellation'), range(0, 6, n => T('C{0}', n)), c.constellation, n => put(y => { y.constellation = n; }), 'c'),
        h('h3', {title: T('Talent levels without the constellation bonus.')}, T('Talents')), Object.entries(TALENTS).map(([t, kind], i) => h('div', {class: 'talent'}, h('span', {class: 'badge-icon'}, t === 'auto' ? icon(x.weapon) : picture('talents', `${k}_${t}`) || icon('star')), h('span', {}, h('b', {}, names[i]?.[lang === 'ru' ? 1 : 0] || T(kind)), h('span', {class: 'dim small'}, T(kind))),
          h('select', {'data-f': t, 'aria-label': T('{0}, level', T(kind)), onchange: e => put(y => { y.talent[t] = +e.target.value; })}, range(1, Math.max(10, talent[t]), n => T('Lv.') + ' ' + n).map(([n, name]) => h('option', {value: n, selected: n === talent[t]}, name)))))),
      h('div', {class: 'stack'}, h('div', {class: 'row spread'}, h('h3', {}, T('Gear')), worn && act('close', T('Unequip artifacts'), () => putMine(m => { for (const y of m.artifacts) if (y.location && wearer(y.location) === wearer(k)) y.location = ''; }, done, T('Artifacts are back in the inventory.')))),
        h('div', {class: 'gear-six'}, w < 0 ? nowhere(x.weapon, T('Choose a weapon'), () => swapArm(k)) : h('article', {class: 'gear-card'}, h('button', {type: 'button', class: 'cover', 'aria-label': T('{0}: level and refinement', weapon(low(mine.weapons[w].key)).name), onclick: () => editArm(w, done, back)}), armFace(mine.weapons[w]), lockButton('weapons', w, done), passive(mine.weapons[w]), h('div', {class: 'gear-bar'}, act('swap', T('Change'), () => swapArm(k), 'quiet'), arms[low(mine.weapons[w].key)] && h('a', {class: 'btn quiet', href: weaponHref(low(mine.weapons[w].key))}, T('Weapon page'), icon('next')))),
          at.map(([s, i]) => i < 0 ? nowhere(s, T('Choose: {0}', T(SLOT[s])), () => swapPiece(k, s)) : pieceCard(i, {done, open: {name: T('{0}: edit', T(SLOT[s])), on: () => editPiece(i, {done, back})}, more: change(() => swapPiece(k, s))}))),
        h('h3', {title: T('Without passives and four-piece bonuses.')}, T('Stats'), h('span', {class: 'dim small'}, ' ', T('Without passives and four-piece bonuses.'))), v ? sheet(v) : empty(T('No numbers for this character yet.')), teams)));
  }
  Object.assign($('dialog'), {about: k, scrollTop: top}).classList.add('wide-dialog', 'character-dialog');
  if (focus) $('dialog').querySelector(`[data-f="${focus}"]`)?.focus();
}
/** A new team with this character in it, unless one is already being built. */
async function newTeam(k) {
  go('#edit/new');
  openEditor('new');
  const key = meta.characters.find(x => teamKey(x.key) === k)?.key;
  if (!key || ed.model.characters.length) return;
  const x = await startGear(key);
  if (ed?.id === 'new' && !ed.model.characters.length) change(m => m.characters.push(x));
}

// ---------------------------------------------------------------------------------------------
// Another weapon or artifact for the character

const swapView = {q: '', set: '', main: new Set(), star: new Set(), free: false, sort: 'crit', up: false}, armSwap = {q: '', star: new Set(), free: false, sort: 'level', up: false};
const freeToggle = (v, fill) => { const s = new Set(v.free ? [1] : []); return h('button', {type: 'button', class: 'press', 'aria-pressed': String(v.free), onclick: e => { v.free = !v.free; e.currentTarget.setAttribute('aria-pressed', String(v.free)); fill(); }}, icon('bag'), T('Not equipped')); };
/** The window for choosing: a bar of filters and a list that grows. */
function swapWindow(k, title, ic, actions, bar, box, back = () => ownCharacter(k)) {
  const d = [h('div', {class: 'dialog-head'}, h('h2', {class: 'row'}, icon(ic), title, face(k, 'round'), h('span', {class: 'dim'}, character(k).name)), h('div', {class: 'row'}, actions, tool('close', T('Back'), shut))), bar, box];
  dialog(...d);
  $('dialog').classList.add('wide-dialog', 'tall');
  $('dialog').back = back;
}
/** What a thing of a choosing window does to the damage of the open team: a share, or one of these two below any share. */
const GAIN_SLOW = -1, GAIN_LOST = -2;
const gainMark = g => h('b', {class: 'num ' + (g > 0 ? 'good' : 'bad') + (g > GAIN_SLOW ? '' : ' word')}, g > GAIN_SLOW ? (g > 0 ? '+' : '') + pct(g) : T(g === GAIN_SLOW ? 'did not finish in time' : 'unplayable'));
const gainBar = g => h('div', {class: 'gear-bar still'}, h('span', {class: 'dim'}, T('Team damage')), gainMark(g));
/** "Order by team damage" of a choosing window, or nothing where the open team cannot be played. It plays `list()` in that team,
    each as `put(character k, one)` makes it, in the shared line; a second press or closing the window stops it. `done(gains)` draws
    the order: by what `list()` gave, the share gained. */
function damageOrder(k, box, list, put, done) {
  if (trouble(ed.model) || ed.error) return null;
  const name = T('Order by team damage');
  let turn = null, stop = false;
  const b = act('sort', name, guard(async () => {
    if (turn) { stop = true; cancelTurn(turn); return; }
    const some = list(), m = played(ed.model), i = m.characters.findIndex(x => x.key === k), tell = text => { b.lastChild.textContent = text; }, going = () => !stop && box.isConnected && $('dialog').open;
    let n = 0;
    stop = false;
    const count = () => T('{0} of {1}', n, some.length), running = () => tell(`${T('Stop')}: ${count()}`), mine1 = turn = {name: () => name, href: location.hash, part: () => n / some.length, count};
    try {
      const work = inLine(mine1, async () => {
        running();
        const was = await playOne(m, ed.lag);
        if (was.error) throw new Error(explain(was.error));
        const slow = new Set();
        const got = await playMany(some.map(x => { const c = clone(m); put(c.characters[i], x); return c; }), ed.lag, going, (j, r, late) => { n++; if (late) slow.add(j); if (!stop) running(); });
        return new Map(some.map((x, j) => [x, got[j] ? versus(got[j].each, was.each)[0] : slow.has(j) ? GAIN_SLOW : GAIN_LOST]));
      });
      if (mine1.state === 'waiting') tell(placeInLine(mine1));
      const gains = await work;
      if (gains && going()) done(gains);
    } finally { turn = null; stop = false; tell(name); }
  }));
  b.classList.add('by-damage');
  return b;
}
/** `team` is the key of the character in the open team: weapons can then be ordered by its damage. */
/** `any` opens the choice out of every weapon of the game; it, `take`, `now` and `back` are for a linked character of a team, as in swapPiece. */
function swapArm(k, opts = {}) {
  const {back = () => ownCharacter(k), team: member, gains} = opts;
  const v = armSwap, box = h('div', {class: 'cards'}), cls = everyone[k].weapon, of = x => arms[low(x.key)] || {name: x.key, rarity: 1, ru: '', en: x.key}, now = opts.now ?? mine.weapons.findIndex(y => y.location && wearer(y.location) === wearer(k)), before = characterStats(k), worn = wornBy('artifacts', k);
  const take = opts.take || (i => { putMine(m => giveTo(m, 'weapons', i, goodName(k)), () => {}); behind = true; back(); });
  const card = i => { const x = mine.weapons[i]; return h('article', {class: 'gear-card' + (i === now ? ' current' : '')}, h('button', {type: 'button', class: 'cover', 'aria-label': T('Equip: {0}', of(x).name), onclick: () => i === now ? shut() : take(i)}), armFace(x), i !== now && before && changes(before, characterStats(k, worn, x), 3), holder(x, k), gains?.has(i) && gainBar(gains.get(i))); };
  if (v.sort === 'dmg' && !gains) v.sort = 'level';
  let found = [];
  const by = {level: (a, b) => a.level - b.level || of(a).rarity - of(b).rarity, star: (a, b) => of(a).rarity - of(b).rarity || a.level - b.level, atk: (a, b) => (armStats(a)[0]?.[1] || 0) - (armStats(b)[0]?.[1] || 0), age: (a, b) => -newer(low(a.key), low(b.key))};
  const all = mine.weapons.map((x, i) => i).filter(i => of(mine.weapons[i]).class === cls);
  const fill = () => {
    const list = all.filter(i => { const x = mine.weapons[i]; return called(of(x), v.q) && (!v.star.size || v.star.has(of(x).rarity)) && (!v.free || !x.location || i === now); });
    found = list;
    const worth = i => gains.get(i) ?? GAIN_LOST - 1;
    list.sort((a, b) => (b === now) - (a === now) || (v.up ? 1 : -1) * (v.sort === 'dmg' ? worth(a) - worth(b) : by[v.sort](mine.weapons[a], mine.weapons[b])) || a - b);
    bar.count(list.length, all.length);
    if (list.length) grow(box, list, card); else box.replaceChildren(all.length ? nothing(reset) : blank(cls, T('No weapons of this type yet'), T('Import your inventory from a GOOD file or add weapons by hand.')));
  };
  const reset = () => { Object.assign(v, {q: '', star: new Set(), free: false}); swapArm(k, opts); };
  const bar = listBar([searchField(T('Search weapons'), v.q, q => { v.q = q; fill(); }), starToggles([5, 4, 3], v.star, fill), freeToggle(v, fill)], sorter([...gains ? [['dmg', T('Team damage')]] : [], ['level', T('Level')], ['star', T('Rarity')], ['atk', T('Base ATK')], ['age', T('Release')]], v, fill), reset);
  fill();
  // a weapon the simulator lacks cannot be played
  const byDamage = member && damageOrder(member, box, () => found.filter(i => i !== now && playsArm({key: member}, mine.weapons[i])), (x, i) => armWith(x, mine.weapons[i]), got => { Object.assign(v, {sort: 'dmg', up: false}); swapArm(k, {...opts, gains: got}); });
  swapWindow(k, T('Change the weapon'), cls, [byDamage, !!opts.any && act('blade', T('Try any weapon'), opts.any), act('plus', T('Add weapon'), () => armGrid(T('Add weapon'), {cls, back: () => swapArm(k, opts), on: w => { putMine(m => { m.weapons.push(newArm(w)); giveTo(m, 'weapons', m.weapons.length - 1, goodName(k)); }, () => {}); behind = true; editArm(mine.weapons.length - 1, characterDone(k), back); }}))], bar.row, box, back);
}
/** `take` and `list` are for a team whose five pieces are not the worn ones: `list` is what it has now. `team` is the key of the
    character in the open team: pieces can then be ordered by its damage, and `gains` is that answer. */
function swapPiece(k, slot, opts = {}) {
  let {back = () => ownCharacter(k), take, list: five, team: member, gains} = opts;
  const v = swapView, box = h('div', {class: 'cards'}), now = mine.artifacts.findIndex(y => y.slotKey === slot && (five ? five.includes(y) : y.location && wearer(y.location) === wearer(k))), all5 = five || wornBy('artifacts', k), before = characterStats(k, all5), rest = all5.filter(x => x.slotKey !== slot);
  const all = mine.artifacts.map((x, i) => i).filter(i => mine.artifacts[i].slotKey === slot), mains = Object.keys(GOOD_STAT).filter(m => all.some(i => mine.artifacts[i].mainStatKey === m));
  v.main = new Set([...v.main].filter(m => mains.includes(m)));
  take ||= i => { putMine(m => giveTo(m, 'artifacts', i, goodName(k)), () => {}); behind = true; back(); };
  const card = i => { const x = mine.artifacts[i]; return pieceCard(i, {cls: i === now ? 'current' : '', open: {name: T('Equip: {0}', suitName(x.setKey)), on: () => i === now ? shut() : take(i)}, more: [i !== now && before && changes(before, characterStats(k, [...rest, x])), holder(x, k), gains?.has(i) && gainBar(gains.get(i))]}); };
  if (v.sort === 'dmg' && !gains) v.sort = 'crit';
  const by = {crit: critOf, worth: x => worth(x), level: x => x.level, star: x => x.rarity * 100 + x.level};
  let found = [];
  const fill = () => {
    const list = all.filter(i => { const x = mine.artifacts[i]; return (!v.set || low(x.setKey) === v.set) && (!v.main.size || v.main.has(x.mainStatKey)) && (!v.free || !x.location || i === now); }), n = new Map(list.map(i => [i, v.sort === 'dmg' ? gains.get(i) ?? GAIN_LOST - 1 : by[v.sort](mine.artifacts[i])]));
    found = list;
    list.sort((a, b) => (b === now) - (a === now) || (v.up ? 1 : -1) * (n.get(a) - n.get(b)) || a - b);
    bar.count(list.length, all.length);
    if (list.length) grow(box, list, card); else box.replaceChildren(all.length ? nothing(reset) : blank(slot, T('No artifacts for this slot yet'), T('Import your inventory from a GOOD file or add artifacts by hand.')));
  };
  const reset = () => { Object.assign(v, {set: '', main: new Set(), free: false}); swapPiece(k, slot, opts); };
  const byDamage = member && damageOrder(member, box, () => found.filter(i => i !== now).slice(0, 40), (x, i) => wearArtifacts(x, [...rest, mine.artifacts[i]]), got => { Object.assign(v, {sort: 'dmg', up: false}); swapPiece(k, slot, {...opts, gains: got}); });
  if (byDamage) byDamage.title = T('Plays the first 40 of the list in this team');
  const bar = listBar([suitPicker(v, () => all.map(i => mine.artifacts[i]), fill), mains.length > 1 && toggles(mains.map(m => [m, statIcon(GOOD_STAT[m]), stat(GOOD_STAT[m])]), v.main, fill, T('Main stat')), freeToggle(v, fill)], sorter([...gains ? [['dmg', T('Team damage')]] : [], ['crit', T('CRIT value')], ['worth', T('Roll value')], ['level', T('Level')], ['star', T('Rarity')]], v, fill), reset);
  fill();
  swapWindow(k, T('Change the artifact'), slot, five ? [byDamage] : [byDamage, now >= 0 && act('close', T('Unequip'), () => { putMine(m => { m.artifacts[now].location = ''; }, () => {}); behind = true; back(); }), act('plus', T('Add artifact'), () => editPiece(null, {slot, who: goodName(k), done: characterDone(k), back}))], bar.row, box, back);
}
/** A button with the set's picture and a list of the sets among `list`. The choice is `v.set`. */
function suitPicker(v, list, fill) {
  // counted when the window opens: things may have been added or deleted since
  const count = () => { const n = {}; for (const x of list()) n[low(x.setKey)] = (n[low(x.setKey)] || 0) + 1; return n; };
  if (!count()[v.set]) v.set = '';
  const shown = h('span'), draw = () => shown.replaceChildren(...v.set ? [suitFace(v.set), h('span', {class: 'cut'}, suitName(v.set))] : [icon('flower'), h('span', {class: 'dim'}, T('All sets'))]), put = k => { v.set = k; draw(); fill(); };
  draw();
  return tileButton(T('Set'), shown, () => { const n = count(); return {search: T('Search artifact sets'), list: [{key: '', face: iconTile(icon('flower')), text: T('All sets'), note: String(list().length), now: !v.set}, ...Object.keys(n).sort(newer).map(k => ({key: k, face: setTile(k), text: suitName(k), words: suitWords(k), note: String(n[k]), now: v.set === k}))], on: put}; });
}

// ---------------------------------------------------------------------------------------------
// The artifact editor

const MAINS = {flower: ['hp'], plume: ['atk'], sands: ['atk_', 'hp_', 'def_', 'eleMas', 'enerRech_'], goblet: ['atk_', 'hp_', 'def_', 'eleMas', ...DAMAGE], circlet: ['critRate_', 'critDMG_', 'atk_', 'hp_', 'def_', 'eleMas', 'heal_']};
/** Change the artifact number `i`, or make a new one when it is null. */
function editPiece(i, {slot = 'flower', who = '', done, back, draft}) {
  const x = i === null ? {setKey: '', slotKey: slot, rarity: 5, level: 0, mainStatKey: MAINS[slot][0], substats: [], location: who, lock: false} : structuredClone(mine.artifacts[i]), was = x.location, stored = i !== null && JSON.stringify(mine.artifacts[i]), box = h('div', {class: 'edit-piece'});
  x.substats = [0, 1, 2, 3].map(n => x.substats[n] || {key: '', value: 0});
  const top = () => Math.max(4 * x.rarity, 0), save = h('button', {type: 'button', class: 'main', onclick: () => {
    x.substats = x.substats.filter(s => s.key && s.value > 0);
    const to = x.location;
    $('dialog').leave = null;
    if (back) back(); else shut();
    putMine(m => { if (i === null) m.artifacts.push(x); const n = i ?? m.artifacts.length - 1; m.artifacts[n] = {...x, location: i === null ? '' : was}; if (to !== (i === null ? '' : was)) giveTo(m, 'artifacts', n, to); }, done);
  }}, i === null ? T('Add artifact') : T('Save'));
  const field = (label, button) => h('div', {class: 'field'}, h('span', {class: 'dim'}, label), button);
  /** Everyone the piece can be on, by their names in the file. */
  const wearers = () => [...new Set([...mine.characters.filter(c => everyone[low(c.key)]).map(c => wearer(c.key) === 'traveler' ? 'Traveler' : c.key), ...x.location && !mine.characters.some(c => wearer(c.key) === wearer(x.location)) ? [x.location] : []])].sort((a, b) => newer(whose({location: a}), whose({location: b})));
  // typing and roll buttons only update what is on the screen: replacing it in the middle of a change would lose the focus and the click
  let parts = [], chip, main, levels, foot, chosen = x.level;
  /** The piece without values that cannot be: they say nothing about its rolls. */
  const sound = () => ({...x, substats: x.substats.filter(s => s.key && s.value && possible(s, x.rarity))});
  // the level follows the rolls up, and back down to the chosen one when a value is corrected
  const put = (s, v, least = 0) => { const from = v < s.value ? chosen : x.level; s.value = v; x.level = Math.max(from, Math.min(top(), Math.max(least, leastLevel(sound())))); sync(); };
  /** The level after one more roll in a line: a piece from the inventory that has all its rolls can only get another by leveling up. */
  const leveled = s => i !== null && s.value && rollsOf(sound()).reduce((a, y) => a + y.rolls.length, 0) >= x.rarity - 2 + Math.floor(x.level / 4) ? 4 * Math.floor(x.level / 4) + 4 : 0;
  /** The control that had the focus is gone or disabled: go to the nearest one that works, not to a field, which would open the keyboard of a phone. */
  const land = row => { if (!document.activeElement || document.activeElement === document.body || document.activeElement.disabled) (row.querySelector('.near button') || row.querySelector('.adds button:not(:disabled)') || row.nextElementSibling?.querySelector('.choose') || row.querySelector('.choose')).focus(); };
  const line = (s, n) => {
    const taken = [x.mainStatKey, ...x.substats.filter(y => y !== s).map(y => y.key)], note = h('div', {class: 'sub-note small dim', id: 'sub-note' + n, 'aria-live': 'polite'});
    const input = h('input', {type: 'text', inputmode: 'decimal', autocomplete: 'off', disabled: !s.key, 'data-f': 'v' + n, 'aria-label': T('Value of substat {0}', n + 1), 'aria-describedby': note.id, onchange: () => { const v = typed(s.key, input.value); if (Number.isNaN(v)) sync(); else put(s, v); setTimeout(() => row.isConnected && land(row)); }});
    const past = [], next = t => valueOf(s.key, x.rarity, (s.value ? tenths(s, x.rarity) : 0) + t);
    const adds = [7, 8, 9, 10].map(t => h('button', {type: 'button', class: 'a' + t, 'data-f': `a${n}-${t}`, title: T('One more roll of {0}%', t * 10), onclick: () => { past.push([s.value, x.level, next(t)]); put(s, next(t), leveled(s)); land(row); }}));
    parts.push(() => {
      const wrong = s.value && !possible(s, x.rarity), good = sound(), shown = !wrong && rollsOf(good).find(y => y.key === s.key), most = leastRolls(s, x.rarity) > x.rarity, full = wrong || most || rollCount(good) >= 2 * x.rarity - 1;
      input.value = s.value ? point(String(s.value)) : '';
      input.setAttribute('aria-invalid', String(!!wrong));
      adds.forEach((b, j) => { b.disabled = !s.key || full; b.textContent = !s.key || wrong || most ? '·' : point(String(next(7 + j))); });
      note.replaceChildren(...wrong ? [h('span', {class: 'near'}, h('span', {class: 'warn'}, T('No such value. Nearest:')), nearest(s, x.rarity).map(v => h('button', {type: 'button', onclick: () => { put(s, v); land(row); }}, figure(s.key, v))))]
        : shown ? [h('span', {class: tone(shown.rolls.length) + ' rolled'}, many(shown.rolls.length, 'roll', 'rolls'), h('span', {class: 'bars'}, shown.rolls.map(b => h('i', {class: 'b' + b}))), past.at(-1)?.[2] === s.value && h('button', {type: 'button', class: 'back', 'aria-label': T('Undo the last roll of substat {0}', n + 1), onclick: () => { const [v, l] = past.pop(); s.value = v; x.level = Math.max(l, Math.min(top(), leastLevel(sound()))); sync(); land(row); }}, T('Undo'))), h('b', {class: 'num'}, percent(shown.sum))]
        : [h('span', {}, s.key ? T('Type the value from the game or press a roll.') : T('Empty line'))]);
    });
    const row = h('div', {class: 'sub-line'}, tileButton(T('Substat {0}', n + 1), s.key ? [statIcon(GOOD_STAT[s.key]), h('span', {class: 'cut'}, stat(GOOD_STAT[s.key]))] : h('span', {class: 'dim'}, '—'), () => ({list: [...SUBS.filter(k => !taken.includes(k)).map(k => ({...statOption(k), now: k === s.key})), {key: '', face: iconTile(icon('close')), text: T('Empty line'), now: !s.key}], on: k => { if (k !== s.key) { s.key = k; s.value = 0; } draw(); }}), {'data-f': 'k' + n}), input, h('div', {class: 'adds'}, adds), note);
    return row;
  };
  const facts = () => JSON.stringify([x.rarity, x.level, x.substats]), before = facts(), opened = JSON.stringify(x);
  if (draft) { Object.assign(x, draft); chosen = x.level; }
  const sync = () => {
    for (const f of parts) f();
    const good = sound(), need = leastLevel(good), few = good.substats.length > 0 && good.substats.length === x.substats.filter(s => s.key).length && x.rarity > 2 && rollCount(good, true) < x.rarity - 2 + Math.floor(x.level / 4);
    chip.className = 'chip-level ' + tone(1 + x.level / 4);
    chip.textContent = '+' + x.level;
    main.replaceChildren(statIcon(GOOD_STAT[x.mainStatKey]), figure(x.mainStatKey, mainValue(x)));
    for (const b of levels.children) b.setAttribute('aria-pressed', String(b.dataset.f === 'l' + x.level));
    foot.replaceChildren(h('span', {class: need > x.level ? 'warn' : 'dim'}, need > top() ? T('More rolls than an artifact can have') : need > x.level ? T('These rolls need +{0}', need) : few ? T('+{0} has more rolls than entered', x.level) : rollCount(good) >= 2 * x.rarity - 1 ? T('All rolls are used') : T('Roll value')), h('b', {class: 'worth ' + tone(worth(good) / .9 - 4)}, percent(worth(good))));
    // an imported piece that is odd from the start can still be saved as it was
    save.disabled = !x.setKey || x.substats.some(s => s.key && !s.value) || facts() !== before && (need > x.level || x.substats.some(s => s.key && !possible(s, x.rarity)));
  };
  const draw = () => {
    const f = document.activeElement?.dataset?.f, stars = [5, 4, 3, ...x.rarity < 3 ? [x.rarity] : []];
    parts = [];
    chip = h('span');
    main = h('div', {class: 'main-value num'});
    foot = h('div', {class: 'row spread'});
    // rolls come every four levels, so a level in between is only offered when the piece came with it
    levels = steps(T('Level'), [...new Set([...Array.from({length: x.rarity + 1}, (_, n) => 4 * n), x.level])].sort((a, b) => a - b).map(n => [n, '+' + n]), x.level, n => { x.level = chosen = n; sync(); }, 'l');
    box.replaceChildren(h('div', {class: 'stack'},
      h('div', {class: 'piece-top'}, h('div', {class: 'pic r' + x.rarity}, setPicture(x), chip), h('div', {class: 'stack'}, tileButton(T('Set'), x.setKey ? [suitFace(low(x.setKey)), h('span', {class: 'cut'}, suitName(x.setKey))] : h('span', {class: 'dim'}, T('Choose a set')), () => ({search: T('Search artifact sets'), list: Object.values(suits).sort((a, b) => newer(a.key, b.key)).map(s => ({key: s.key, face: setTile(s.key), text: s.name, words: suitWords(s.key), now: low(x.setKey) === s.key})), on: k => { x.setKey = goodKey(suits[k].en); draw(); }}), {'data-f': 'set'}),
        toggleOne(T('Slot'), Object.entries(SLOT).map(([s, n]) => [s, icon(s), T(n)]), x.slotKey, s => { x.slotKey = s; if (!MAINS[s].includes(x.mainStatKey)) x.mainStatKey = MAINS[s][0]; x.substats = x.substats.map(y => y.key === x.mainStatKey ? {key: '', value: 0} : y); draw(); }))),
      h('div', {class: 'fields two'}, field(T('Main stat'), tileButton(T('Main stat'), [statIcon(GOOD_STAT[x.mainStatKey]), h('span', {class: 'cut'}, stat(GOOD_STAT[x.mainStatKey]))], () => ({list: MAINS[x.slotKey].map(k => ({...statOption(k), now: k === x.mainStatKey})), on: k => { x.mainStatKey = k; x.substats = x.substats.map(y => y.key === k ? {key: '', value: 0} : y); draw(); }}), {'data-f': 'main', disabled: MAINS[x.slotKey].length < 2})), main),
      h('div', {class: 'row'}, h('span', {class: 'dim'}, T('Rarity')), steps(T('Rarity'), stars.map(n => [n, n + '★']), x.rarity, n => { x.rarity = n; x.level = chosen = Math.min(x.level, top()); draw(); }, 'r')),
      h('div', {class: 'row'}, h('span', {class: 'dim'}, T('Level')), levels),
      field(T('Who wears it'), tileButton(T('Who wears it'), x.location ? [face(whose(x), 'round'), h('span', {class: 'cut'}, character(whose(x)).name)] : [icon('bag'), h('span', {class: 'dim'}, T('Inventory'))], () => ({search: mine.characters.length > 8 && T('Name'), list: [{key: '', face: iconTile(icon('bag')), text: T('Inventory'), now: !x.location}, ...wearers().map(k => ({...characterOption(whose({location: k})), key: k, now: !!x.location && wearer(k) === wearer(x.location)}))], on: k => { x.location = k; draw(); }}), {'data-f': 'who'}))),
    h('div', {class: 'stack'}, x.substats.map(line), foot));
    sync();
    if (f) box.querySelector(`[data-f="${f}"]`)?.focus();
  };
  draw();
  const lock = tool(x.lock ? 'lock' : 'unlock', x.lock ? T('Locked') : T('Unlocked'), () => { x.lock = !x.lock; const b = tool(x.lock ? 'lock' : 'unlock', x.lock ? T('Locked') : T('Unlocked'), lock.onclick); lock.replaceChildren(...b.childNodes); lock.title = b.title; lock.setAttribute('aria-label', b.title); bin && (bin.disabled = x.lock); });
  const bin = i !== null && act('bin', T('Delete'), () => { $('dialog').leave = null; if (back) back(); else shut(); putMine(m => m.artifacts.splice(i, 1), done, T('Deleted: {0}', suitName(x.setKey))); }, 'risky');
  if (bin) bin.disabled = !!x.lock;
  dialog(h('div', {class: 'dialog-head'}, h('h2', {}, i === null ? T('New artifact') : T('Edit the artifact')), h('div', {class: 'row'}, lock, tool('close', T('Close'), shut))), box, h('div', {class: 'row spread foot'}, bin || h('span'), save));
  $('dialog').classList.add('middle');
  $('dialog').back = back;
  $('dialog').leave = () => {
    // a number still being typed counts too
    if (box.contains(document.activeElement)) document.activeElement.blur();
    if (JSON.stringify(x) === opened) return;
    return () => say(T('The artifact was not saved.'), T('Continue editing'), () => {
      const n = i === null ? null : mine.artifacts.findIndex(y => JSON.stringify(y) === stored);
      if (n === -1) say(T('This artifact has changed since.')); else editPiece(n, {slot, who, done, back, draft: x});
    });
  };
}
/** One of a few, with icons: [[key, icon, name]]. */
const toggleOne = (label, list, now, on) => h('div', {class: 'toggles', role: 'group', 'aria-label': label}, list.map(([k, face, name]) => h('button', {type: 'button', 'data-f': 't' + k, 'aria-pressed': String(k === now), 'aria-label': name, title: name, onclick: () => on(k)}, face)));

// ---------------------------------------------------------------------------------------------
// Many at once

/** A menu for everything the filters leave: `shown()` gives the numbers. */
function bulkButton(part, shown, done) {
  return h('button', {type: 'button', 'aria-haspopup': 'true', onclick: e => {
    const list = shown(), of = f => list.filter(i => f(mine[part][i])), worn = of(x => x.location), open = of(x => !x.lock), locked = of(x => x.lock);
    const row = (icon, text, some, f, said, bad) => some.length > 0 && {icon, text, bad, note: int(some.length), on: () => putMine(m => f(m, new Set(some)), done, T(said, int(some.length)))};
    openMenu(e.currentTarget, [T('For everything the filters leave: {0}', int(list.length)),
      part === 'weapons' && row('up', T('Level to 90'), of(x => x.level < 90), (m, s) => { for (const i of s) Object.assign(m[part][i], {level: 90, ascension: 6}); }, 'Now at level 90: {0}'), row('close', T('Unequip'), worn, (m, s) => { for (const i of s) m[part][i].location = ''; }, 'Unequipped: {0}'), row('lock', T('Lock them'), open, (m, s) => { for (const i of s) m[part][i].lock = true; }, 'Locked now: {0}'), row('unlock', T('Unlock them'), locked, (m, s) => { for (const i of s) m[part][i].lock = false; }, 'Unlocked now: {0}'),
      open.length > 0 && null, row('bin', T('Delete the unlocked'), open, (m, s) => { m[part] = m[part].filter((_, i) => !s.has(i)); }, 'Deleted: {0}', true)].filter(x => x !== false), {label: T('Actions')});
  }}, T('Actions'), icon('down'));
}
/** Pieces that look like one: a second scan of the same artifact, or the same one before it was leveled. Returns {number: group}. */
function duplicates(all) {
  const same = {}, group = new Map(), out = new Map();
  all.forEach((x, i) => { (same[[low(x.setKey), x.slotKey, x.mainStatKey, x.rarity]] ||= []).push(i); });
  const grew = (a, b) => {
    if (a.level > b.level) [a, b] = [b, a];
    let sum = 0;
    for (const s of a.substats) if (s.key && !b.substats.some(y => y.key === s.key && y.value >= s.value - .11)) return false;
    for (const s of b.substats) if (s.key && ROLL[s.key]) sum += (s.value - (a.substats.find(y => y.key === s.key)?.value || 0)) / rollOf(s.key, b.rarity);
    const n = Math.floor(b.level / 4) - Math.floor(a.level / 4);
    return n ? sum > .7 * n - .1 && sum < n + .1 : Math.abs(sum) < .05;
  };
  const root = i => { while (group.has(i)) i = group.get(i); return i; };
  for (const v of Object.values(same)) for (let a = 0; a < v.length; a++) for (let b = a + 1; b < v.length; b++) if (grew(all[v[a]], all[v[b]])) { const [p, q] = [root(v[a]), root(v[b])]; if (p !== q) group.set(Math.max(p, q), Math.min(p, q)); }
  for (const i of group.keys()) { out.set(i, root(i)); out.set(root(i), root(i)); }
  return out;
}
