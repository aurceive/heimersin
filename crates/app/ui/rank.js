'use strict';
// Rankings of equipment by the team's damage: every weapon and set for a character of the open team, and the artifacts of the
// inventory for one slot; and own teams side by side. After the equipment rankings of Stellar Optimizer (docs/interface.md).
// Loaded before base.js and uses its pieces when called.

let rankMine = false, rankAll = new Set();
const baseOpen = new Set(), toggleTo = (set, k, on) => { if (on) set.add(k); else set.delete(k); };

/** The rest of the team: a ranking stays true while only the ranked thing itself changes. */
const rankKey = (e, k, kind) => { const m = played(e.model), x = m.characters.find(x => x.key === k); for (const f of kind === 'weapon' ? ['weapon', 'refine', 'arm', 'params'] : ['sets']) x[f] = 0; return flat(m) + e.lag; };
/** The best copy of a weapon among the owned ones. */
const bestArm = w => mine.weapons.filter(x => low(x.key) === w).sort((a, b) => b.refinement - a.refinement || b.level - a.level)[0];
/** What to try: {key, and of a weapon refine, own, level}. Owned weapons have their own refinement and level, the rest are at 90. */
function contenders(x, kind) {
  if (kind === 'sets') return meta.sets.map(s => ({key: s.key}));
  return meta.weapons.filter(w => w.class === pick[x.key].class).map(w => {
    const got = bestArm(w.key), refine = got?.refinement ?? w.refine;
    return {key: w.key, refine, own: !!got, level: got ? levelOf(got) : [90, 90]};
  });
}
const putContender = (kind, r) => y => { if (kind === 'sets') y.sets = [{key: r.key, count: 4}]; else { Object.assign(y, {weapon: r.key, refine: r.refine, params: clone(pick[r.key].params)}); setLevel(y, 'arm', r.level); } };
const wearsIt = (x, kind, r) => kind === 'sets' ? x.sets.length === 1 && x.sets[0].key === r.key && x.sets[0].count > 3 : x.weapon === r.key && x.refine === r.refine && (x.arm || [90, 90]) + '' === r.level + '';
QUESTIONS.rank = {title: ([k, kind]) => `${T('What to replace it with')}: ${kind === 'sets' ? T('Artifact sets') : T('Weapons')}, ${character(k).name}`, box: 'ed-ranks', tab: ([k]) => k, key: (e, [k, kind]) => rankKey(e, k, kind), stock: (e, [, kind]) => kind === 'weapon' && 'weapons', draw: () => drawRanks(), work: async (run, [k, kind]) => {
  const m = played(run.e.model), i = m.characters.findIndex(x => x.key === k), list = contenders(m.characters[i], kind), got = [];
  run.all = list.length;
  run.show = () => got.length ? {out: got.filter(r => r === null).length, rows: list.map((c, n) => got[n] && {...c, dps: got[n].mean, ...wearsIt(m.characters[i], kind, c) && {worn: true}}).filter(Boolean).sort((a, b) => b.dps - a.dps)} : null;
  await playFor(run, list.map(c => { const n = clone(m); putContender(kind, c)(n.characters[i]); return n; }), got);
}};
function drawRanks() {
  const box = $('ed-ranks');
  if (!box) return;
  const k = tabNow(), e = ed, x = e.model.characters.find(y => y.key === k);
  if (!x) return;
  const kinds = [['weapon', T('Weapons')], ...x.own ? [] : [['sets', T('Artifact sets')]]];
  const said = !trouble(e.model) && baseSays(e), known = kind => said?.ref && baseRows(said, x, kind).length > 1;
  const apart = said?.ref && !said.now && kinds.some(([kind]) => known(kind));
  const mineOnly = () => mine.weapons.length > 0 && h('button', {type: 'button', class: 'press', 'aria-pressed': String(rankMine), onclick: () => { rankMine = !rankMine; drawRanks(); }}, icon('user'), T('Mine'));
  const from = () => h('span', {class: 'chip base-chip'}, T('From the Base'));
  const part = ([kind, name]) => {
    const ask = `rank:${k}:${kind}`, any = askedNow(e.id, ask)?.show() || answersOf(e.id)[ask]?.data, base = known(kind), alone = base && said.now && !any && !askedNow(e.id, ask) && !answersOf(e.id)[ask];
    const {data: r, run, old, head, notes} = askHead(ask, alone ? [name, ' ', from()] : name, kind === 'weapon' && (any || base) && mineOnly(), 'b',
      base && said.now ? kind === 'weapon' ? T('Calculate all {0}', contenders(x, kind).length) : T('Calculate with these stats') : null, apart && base);
    // the Base's list: in place of the user's own answer until there is one, then folded under it
    if (alone) return h('div', {class: 'stack tight-stack'}, head, baseRanking(said, x, kind));
    const under = base && h('details', {class: 'from-base', open: baseOpen.has(kind), ontoggle: v => toggleTo(baseOpen, kind, v.target.open)}, h('summary', {id: `ed-base-${kind}`}, T('From the Base')), h('div', {class: 'stack tight-stack'}, baseRanking(said, x, kind)));
    const rows = r ? r.rows.filter(y => kind === 'sets' || !rankMine || y.own || wearsIt(x, kind, y)) : [], now = r?.rows.find(y => wearsIt(x, kind, y)), versus = now?.dps ?? e.result?.mean, top = rows[0]?.dps, some = rankAll.has(kind) ? rows : rows.slice(0, 8);
    const line = y => { const d = versus ? y.dps / versus - 1 : 0, on = y === now; return h('button', {type: 'button', class: 'step rank-line' + (on ? ' on' : ''), style: tint(k), disabled: !!old, title: on ? T('Now') : T('Use: {0}', weaponOrSet(kind, y.key)), onclick: () => { if (!on) edit1(k, putContender(kind, y)); }},
      h('span', {class: 'tile small-tile r' + (kind === 'sets' ? 5 : arms[y.key]?.rarity || 4)}, kind === 'sets' ? picture('sets', y.key + '_flower') || picture('sets', y.key + '_circlet') || icon('flower') : picture('weapons', y.key) || icon('blade')), h('span', {class: 'cut'}, weaponOrSet(kind, y.key), kind === 'weapon' && h('span', {class: 'dim num'}, ` R${y.refine}` + (y.level[0] < 90 ? `, ${T('Lv.')} ${y.level[0]}` : '')), y.own && [' ', icon('user', 'mine-mark')]),
      h('span', {class: 'num'}, int(y.dps), ' ', h('b', {class: on ? 'dim' : d > 0 ? 'good' : 'bad'}, on ? T('now') : versus ? (d > 0 ? '+' : '') + pct(d) : '')), h('i', {class: 'bar', style: `width:${top ? y.dps / top * 100 : 0}%`})); };
    return h('div', {class: 'stack tight-stack'}, head, notes,
      r ? [h('div', {class: 'rank-lines' + (old ? ' old' : ''), 'data-rows': true}, some.map(line)), rows.length > 8 && h('button', {type: 'button', class: 'quiet', onclick: () => { toggle(rankAll, kind); drawRanks(); }}, rankAll.has(kind) ? T('Only the best') : T(r.cut ? 'Show the best {0}' : 'Show all: {0}', rows.length)), r.out > 0 && h('p', {class: 'dim small'}, T('Cannot play this rotation: {0}', r.out))]
        : !run && !base && !said?.loading && empty(kind === 'sets' ? T('Every four-piece set with the same main stats and rolls.') : T('Every weapon the simulator knows, yours with their own refinement and level.')),
      under, said?.loading && h('div', {class: 'base-wait dim small', 'aria-busy': 'true'}, T('Loading…')));
  };
  box.replaceChildren(...[h('div', {class: 'row spread'}, h('h3', {}, T('What to replace it with')), (!said?.ref || kinds.some(([kind]) => answersOf(e.id)[`rank:${k}:${kind}`] || askedNow(e.id, `rank:${k}:${kind}`))) && h('span', {class: 'dim small'}, T('The rest of the gear stays the same. A press puts it on.'))), said?.other && h('p', {class: 'small base-other'}, T(NOT_OF[said.other]), ' ', baseLink(said.id)),
    apart && h('p', {class: 'small base-other'}, T('The Base’s ranking, for its own gear. Different here: {0}', teamNames(said.differ)), ' ', baseLink(said.id)),
    said?.failed && h('p', {class: 'small base-other'}, T('The Base did not answer'), ' ', h('button', {type: 'button', onclick: said.failed}, T('Try again'))), h('div', {class: 'ranks-two'}, kinds.map(part))].filter(Boolean));
}
const weaponOrSet = (kind, key) => kind === 'sets' ? setName(key) : weapon(key).name;

// ---------------------------------------------------------------------------------------------
// The Base's rankings in an own team (docs/pages.md). They are matched by content, so nothing about where a team came from is kept.

/** The rotation of a team of the Base with the same rounds as `m`, if it has one. */
const baseRotation = (d, m) => {
  const mine = unpack(pack(m)).rounds.join('|');
  return d.rotations.find(r => unpack({characters: d.calcs.find(c => c.rotation === r.id)?.characters || [], rounds: r.rounds}).rounds.join('|') === mine);
};
const ordered = v => JSON.stringify(v, (_, x) => x && typeof x === 'object' && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([a], [b]) => a < b ? -1 : 1)) : x);
/** A character's build without what it is called: `who` must be the same for a ranking to say anything, and `gear` for its rows to be pressed. */
const BUILD = {
  cons: y => y.cons, talents: y => y.talents, levels: y => y.level || [90, 90], upgrades: y => [...y.off || []].sort(),
  gear: y => [y.weapon, y.refine, y.arm || [90, 90], y.params || {}, y.sets.map(p => [p.key, p.count]).sort(), y.sands, y.goblet, y.circlet, y.free, !!y.own],
};
const atCalc = (c, x) => c.characters.find(y => sameCharacter(y.key, x.key));
const sameAs = (c, m, what) => m.characters.every(x => { const y = atCalc(c, x); return y && ordered(BUILD[what](y)) === ordered(BUILD[what](x)); });
const unreachable = new Set(); // teams of the Base whose file did not come
/** What the Base has about the open team: nothing, {loading}, {failed}, {other: why it does not apply, id, r} or {calcs, now, ref,
    differ}: the calculations in the same conditions and the one with the same gear. Without such a one `ref` is the nearest, the one
    the rows are compared with, and `differ` names who wears something else. */
function baseSays(e) {
  const m = e.model, id = teamId(m.characters.map(x => x.key));
  if (!baseTeams?.some(s => s.id === id)) return null;
  const d = loaded[id];
  if (!d) {
    if (unreachable.has(id)) return {failed: () => { unreachable.delete(id); drawRanks(); }};
    baseTeam(id).then(() => drawRanks(), () => { unreachable.add(id); drawRanks(); });
    return {loading: true};
  }
  const r = baseRotation(d, m);
  if (!r) return {other: 'rotation', id};
  const no = other => ({other, id, r});
  let calcs = d.calcs.filter(c => c.rotation === r.id && plays(c) && c.characters.length === m.characters.length);
  // a rotation that was never calculated has no ranking to speak of
  if (!calcs.length) return null;
  calcs = calcs.filter(c => c.energy === (m.dry ? 'none' : 'usual'));
  if (!calcs.length) return no('energy');
  if (e.lag + '' !== LAGS[0] + '') return no('delay');
  for (const what of ['cons', 'talents', 'levels', 'upgrades']) {
    calcs = calcs.filter(c => sameAs(c, m, what));
    if (!calcs.length) return no(what);
  }
  calcs.sort((a, b) => b.mean - a.mean);
  const others = c => m.characters.filter(x => ordered(BUILD.gear(atCalc(c, x))) !== ordered(BUILD.gear(x))).map(x => x.key);
  const now = calcs.find(c => sameAs(c, m, 'gear'));
  if (now) return {calcs, now, ref: now, differ: [], id, r};
  // the sort keeps the order of the best among those that differ in as many
  const ref = [...calcs].sort((a, b) => others(a).length - others(b).length)[0];
  return {calcs, ref, differ: others(ref), id, r};
}
const NOT_OF = {rotation: 'The Base has a ranking for another rotation', energy: 'The Base has a ranking for other energy', delay: 'The Base has a ranking for another input delay',
  cons: 'The Base has a ranking for other constellations', talents: 'The Base has a ranking for other talents', levels: 'The Base has a ranking for other levels',
  upgrades: 'The Base has a ranking for other upgrades'};
const rankedBy = (kind, y) => kind === 'sets' ? y.sets.map(p => p.key + p.count).sort().join() : [y.weapon, y.refine, y.arm || [90, 90]].join();
/** The best calculation for every weapon or sets of the character, the one that is on in place of the best of its own. */
function baseRows(said, x, kind) {
  const best = new Map([[rankedBy(kind, atCalc(said.ref, x)), said.ref]]);
  for (const c of said.calcs) { const k = rankedBy(kind, atCalc(c, x)); if (!best.has(k)) best.set(k, c); }
  return [...best.values()].sort((a, b) => b.mean - a.mean);
}
/** Put on the whole build of a row: the gear of everyone, as it was calculated. */
function putBuild(c) {
  const e = ed, before = JSON.stringify(e.model), changed = e.model.characters.filter(x => ordered(BUILD.gear(atCalc(c, x))) !== ordered(BUILD.gear(x))).map(x => x.key);
  change(m => {
    for (const x of m.characters) {
      const y = atCalc(c, x);
      for (const f of ['weapon', 'refine', 'params', 'sets', 'sands', 'goblet', 'circlet', 'free', 'arm']) if (y[f] === undefined) delete x[f]; else x[f] = clone(y[f]);
      delete x.picked;
    }
  });
  say(T('The whole build is on. Changed: {0}', teamNames(changed)), T('Undo'), () => { if (ed === e && e.past.at(-1) === before) undo(); });
}
/** The list of one kind: its rows, what they stand for and the version that counted them. */
function baseRanking(said, x, kind) {
  const rows = baseRows(said, x, kind), owned = y => kind === 'weapon' && mine.weapons.some(w => low(w.key) === y.weapon);
  const worn = !!said.now, shown = kind === 'sets' || !rankMine ? rows : rows.filter(c => c === said.now || owned(atCalc(c, x))), open = 'base:' + kind, top = rows[0].mean;
  const line = c => {
    const y = atCalc(c, x), on = c === said.now, d = c.mean / (worn ? said.ref.mean : top) - 1, key = kind === 'sets' ? y.sets[0]?.key : y.weapon;
    const also = said.ref.characters.flatMap(a => { const b = atCalc(c, a); return sameCharacter(a.key, x.key) ? [] : [b.weapon !== a.weapon && `${character(a.key).name}: ${weapon(b.weapon).name}`, rankedBy('sets', b) !== rankedBy('sets', a) && `${character(a.key).name}: ${setsName(b)}`]; }).filter(Boolean);
    // rows for other gear than the team's cannot be pressed: how well their order holds there is not known
    return h(worn ? 'button' : 'div', {...worn && {type: 'button', onclick: () => { if (!on) putBuild(c); }}, class: 'step rank-line' + (on ? ' on' : ''), style: tint(x.key), title: on ? T('Now') : also.length ? also.join(', ') : worn && T('Use: {0}', kind === 'sets' ? setsName(y) : weapon(y.weapon).name)},
      h('span', {class: 'tile small-tile r' + (kind === 'sets' ? 5 : arms[key]?.rarity || 4)}, kind === 'sets' ? picture('sets', key + '_flower') || picture('sets', key + '_circlet') || icon('flower') : picture('weapons', key) || icon('blade')),
      h('span', {class: 'cut'}, kind === 'sets' ? setsName(y) : weapon(y.weapon).name, kind === 'weapon' && h('span', {class: 'dim num'}, ` R${y.refine}`), owned(y) && [' ', icon('user', 'mine-mark')], also.length > 0 && h('span', {class: 'dim small also'}, also.join(', '))),
      h('span', {class: 'num'}, h('b', {class: on || !d && !worn ? 'dim' : d > 0 ? 'good' : 'bad'}, on ? T('now') : !worn && !d ? T(kind === 'sets' ? 'best' : 'best|weapon') : (d > 0 ? '+' : '') + pct(d))), h('i', {class: 'bar', style: `width:${c.mean / top * 100}%`}));
  };
  const some = rankAll.has(open) ? shown : shown.slice(0, 8), of = contenders(x, kind).length, old = said.ref.engine !== meta.engine || said.ref.version !== meta.version;
  return [h('div', {class: 'rank-lines'}, some.map(line)),
    shown.length > 8 && h('button', {type: 'button', class: 'quiet', onclick: () => { toggle(rankAll, open); drawRanks(); }}, rankAll.has(open) ? T('Only the best') : T('Show all: {0}', shown.length)),
    h('p', {class: 'dim small'}, worn && [T('A press puts on the whole build'), '. '], kind === 'weapon' ? T('Baseline weapons only: {0} of {1}. Stats are fitted again for each.', rows.length, Math.max(of, rows.length)) : T('Stats are fitted again for each.'), old && ' ' + T('Counted by {0}, version {1}.', said.ref.engine, said.ref.version))];
}

// ---------------------------------------------------------------------------------------------
// Artifacts of one slot

/** The team's damage with each of these artifacts (numbers in the inventory) in the slot: a map of gains against now. */
async function slotGains(k, slot, five, list, going, step) {
  if (!going()) return new Map();
  const m = played(ed.model), i = m.characters.findIndex(x => x.key === k), rest = five.filter(y => y.slotKey !== slot), was = await playOne(m, ed.lag);
  if (was.error) throw new Error(explain(was.error));
  const got = await playMany(list.map(n => { const c = clone(m); wearArtifacts(c.characters[i], [...rest, mine.artifacts[n]]); return c; }), ed.lag, going, step);
  return new Map(list.map((n, j) => [n, got[j] ? versus(got[j].each, was.each)[0] : -1]));
}

// ---------------------------------------------------------------------------------------------
// Own teams side by side

function compareDialog(first) {
  const chosen = new Set(first.slice(0, 6).map(x => x.id)), box = h('div', {class: 'stack'}), playable = own.map(current).filter(finished), fights = new Map();
  let turn = 0;
  const cell = (x, base) => {
    const same = base?.key === x.key ? base : null, diff = f => same && JSON.stringify(f(x) ?? null) !== JSON.stringify(f(same) ?? null) ? 'changed' : '';
    return h('div', {class: 'versus-character', style: tint(x.key)}, h('div', {class: 'row tight ' + (base && !same ? 'changed' : '')}, face(x.key, 'round'), h('b', {class: 'cut'}, character(x.key).name)), h('div', {class: 'row tight'}, h('span', {class: diff(y => y.cons)}, consBadge(x.cons)), h('span', {class: diff(y => y.talents)}, talentTag(x.talents))),
      h('div', {class: 'row tight'}, h('span', {class: diff(y => [y.weapon, y.refine, y.arm])}, armTile(x)), h('span', {class: 'row tight ' + diff(y => y.sets)}, (x.sets || []).map(suitTile)), h('span', {class: 'row tight ' + diff(y => [y.sands, y.goblet, y.circlet])}, ['sands', 'goblet', 'circlet'].map(s => h('span', {title: stat(x[s])}, statIcon(x[s]))))), x.own && h('span', {class: 'tag'}, T('Real artifacts')));
  };
  const draw = () => {
    const list = playable.filter(x => chosen.has(x.id)).sort((a, b) => (fights.get(b.id)?.mean || 0) - (fights.get(a.id)?.mean || 0)), base = list[0], best = fights.get(base?.id);
    box.replaceChildren(list.length < 2 ? empty(T('Choose at least two teams.')) : h('div', {class: 'versus-teams'}, list.map(x => { const r = fights.get(x.id), d = r && best && x !== base && versus(r.each, best.each); return h('section', {class: 'card'}, h('a', {class: 'cut', href: deskLink(x.id)}, h('b', {}, x.name)),
      h('div', {class: 'row spread'}, h('b', {class: 'dps'}, r === undefined ? '…' : r ? int(r.mean) : T('unplayable')), d ? h('span', {class: 'num bad'}, pct(d[0])) : r && list.length > 1 && h('span', {class: 'good'}, T('best'))), h('div', {class: 'versus-characters'}, x.model.characters.map((y, i) => cell(y, x === base ? null : base.model.characters.find(z => z.key === y.key) || base.model.characters[i]))),
      h('p', {class: 'dim small'}, x.model.dry ? T('no starting energy') : '', x !== base && base.model.rounds.join() !== x.model.rounds.join() ? h('span', {class: 'changed'}, T('another rotation')) : '')); })));
  };
  const count = guard(async () => {
    const t = ++turn, need = playable.filter(x => chosen.has(x.id) && !fights.has(x.id)), lag = LAGS[0];
    draw();
    const going = () => t === turn && $('dialog').open && box.isConnected, seat = {name: () => T('Compare teams'), href: location.hash}, work = need.length ? inLine(seat, () => playMany(need.map(x => x.model), lag, going, () => {})) : [];
    if (seat.state === 'waiting') box.prepend(inPlace(seat));
    const got = await work;
    if (!got) return;
    need.forEach((x, i) => { if (got[i] !== undefined) fights.set(x.id, got[i]); });
    if (t === turn) draw();
  });
  const add = h('button', {type: 'button', 'aria-haspopup': 'true', onclick: b => openMenu(b.currentTarget, playable.map(x => ({text: x.name, note: x.rating ? int(x.rating.mean) : '', now: chosen.has(x.id), on: () => { if (!chosen.delete(x.id)) { if (chosen.size > 5) return say(T('No more than six at once.')); chosen.add(x.id); } count(); }})), {label: T('Teams'), search: T('Name')})}, icon('team'), T('Choose teams'), icon('down'));
  dialog(dialogHead(T('Compare teams')), h('div', {class: 'row spread'}, h('span', {class: 'dim'}, T('All of them play the same 300 fights. What differs from the best one is outlined.')), add), box);
  $('dialog').classList.add('wide-dialog');
  count();
}
