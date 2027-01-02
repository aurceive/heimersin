'use strict';
// Rankings of equipment by the team's damage: every weapon and set for a character of the open team, and the artifacts of the
// inventory for one slot; and own teams side by side. After the equipment rankings of Stellar Optimizer (docs/interface.md).
// Loaded before base.js and uses its pieces when called.

let rankMine = false, rankFit = true, rankAll = new Set();
const baseOpen = new Set(), toggleTo = (set, k, on) => { if (on) set.add(k); else set.delete(k); };

/** The rest of the team: a ranking stays true while only the ranked thing itself changes. */
const rankKey = (e, k, kind, fit) => { const m = played(e.model), x = m.characters.find(x => x.key === k); for (const f of [...kind === 'weapon' ? ['weapon', 'refine', 'arm', 'params'] : kind === 'sets' ? ['sets'] : [], ...fit ? ['sands', 'goblet', 'circlet', 'free'] : []]) x[f] = 0; return flat(m) + e.lag; };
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
const putContender = (kind, r) => y => { if (r.stand) [y.sands, y.goblet, y.circlet, y.free] = clone(r.stand); if (kind === 'mains') return; if (kind === 'sets') y.sets = [{key: r.key, count: 4}]; else { Object.assign(y, {weapon: r.key, refine: r.refine, params: clone(pick[r.key].params)}); setLevel(y, 'arm', r.level); } };
const wearsIt = (x, kind, r) => kind === 'mains' ? [x.sands, x.goblet, x.circlet] + '' === r.key : kind === 'sets' ? x.sets.length === 1 && x.sets[0].key === r.key && x.sets[0].count > 3 : x.weapon === r.key && x.refine === r.refine && (x.arm || [90, 90]) + '' === r.level + '';
const RANKED = {weapon: 'Weapons', sets: 'Artifact sets', mains: 'Main stats'};
/** The model with the stats of one character fitted to it, all of them or with the main stats as they are. Kept in the answer, so that
    a calculation that was cut short goes on. */
async function fitted(run, model, k, hold) {
  const id = 'fit' + hash(flat(model)), x = clone(model), y = x.characters.find(y => y.key === k);
  if (!run.got[id]) try { const z = (await engineAsk({refit: {model, lag: run.lag, who: k, hold}}, 120)).characters.find(y => y.key === k); run.got[id] = [z.sands, z.goblet, z.circlet, z.free]; } catch { /* it cannot be played: the fights will say so */ }
  if (run.got[id]) [y.sands, y.goblet, y.circlet, y.free] = clone(run.got[id]);
  return x;
}
/** Fit and play the models a few at a time; `take(n, model, answer)` hears of each. */
async function fitAndPlay(run, models, k, hold, take) {
  pool ||= makePool();
  for (let i = 0; i < models.length && !run.stop; i += pool.n) {
    const some = await Promise.all(models.slice(i, i + pool.n).map(m => fitted(run, m, k, hold)));
    (await playFor(run, some)).forEach((r, n) => take(i + n, some[n], r));
  }
}
/** Other main stats of a character: every one alone first, then the three best of each artifact together, as the Base does. */
QUESTIONS.mains = {title: ([k]) => `${T('Main stats')}, ${character(k).name}`, box: 'ed-ranks', tab: ([k]) => k, key: (e, [k]) => rankKey(e, k, 'mains', true), draw: () => drawRanks(), work: async (run, [k]) => {
  const m = played(run.e.model), x = m.characters.find(x => x.key === k), slots = ['sands', 'goblet', 'circlet'], now = slots.map(s => x[s]), rows = new Map(), own = pick[k].element + '%';
  // a goblet of another element only loses the slot
  const fits = s => !/^(pyro|hydro|cryo|electro|anemo|geo|dendro)%$/.test(s) || s === own || now.includes(s);
  const wearing = v => { const n = clone(m), y = n.characters.find(y => y.key === k); slots.forEach((s, i) => { y[s] = v[i]; }); roomy(y); return n; };
  run.show = () => rows.size ? {rows: [...rows.values()].filter(r => r.dps).sort((a, b) => b.dps - a.dps), out: [...rows.values()].filter(r => !r.dps).length} : null;
  const play = async list => { list = list.filter(v => !rows.has(v + '')); await fitAndPlay(run, list.map(wearing), k, true, (n, y, r) => { if (r !== undefined) { const z = y.characters.find(y => y.key === k); rows.set(list[n] + '', {key: list[n] + '', stand: [z.sands, z.goblet, z.circlet, z.free], dps: r?.mean, ...list[n] + '' === now + '' && {worn: true}}); } }); };
  const singles = [now, ...slots.flatMap((s, i) => meta[s].filter(v => v !== now[i] && fits(v)).map(v => now.with(i, v)))];
  run.all = singles.length + 20;
  await play(singles);
  if (run.stop) return;
  const top = Math.max(...[...rows.values()].map(r => r.dps || 0));
  const near = slots.map((s, i) => singles.filter(v => v.every((y, j) => j === i || y === now[j])).map(v => [v[i], rows.get(v + '')?.dps || 0]).filter(y => y[1] >= .9 * top).sort((a, b) => b[1] - a[1]).slice(0, 3).map(y => y[0]));
  const both = near[0].flatMap(a => near[1].flatMap(b => near[2].map(c => [a, b, c]))).filter(v => !rows.has(v + ''));
  run.all = run.done + both.length;
  await play(both);
}};
/** Move the free rolls that the main stats leave no room for to where there is some, as the Base does. */
function roomy(x) {
  let extra = 0;
  x.free = x.free.map((n, i) => { const over = Math.max(0, n - room(x, i)); extra += over; return n - over; });
  for (; extra > 0; extra--) { const i = x.free.map((n, i) => [n < room(x, i) ? n : -1, i]).sort((a, b) => b[0] - a[0])[0][1]; x.free[i]++; }
}
QUESTIONS.rank = {title: ([k, kind]) => `${T('What to replace it with')}: ${T(RANKED[kind])}, ${character(k).name}`, box: 'ed-ranks', tab: ([k]) => k, key: (e, [k, kind, fit]) => rankKey(e, k, kind, fit), stock: (e, [, kind]) => kind === 'weapon' && 'weapons', draw: () => drawRanks(), work: async (run, [k, kind, fit]) => {
  const m = played(run.e.model), i = m.characters.findIndex(x => x.key === k), list = contenders(m.characters[i], kind), got = [];
  run.all = list.length;
  run.show = () => got.length ? {out: got.filter(r => r === null).length, rows: list.map((c, n) => got[n] && {...c, dps: got[n].mean, ...wearsIt(m.characters[i], kind, c) && {worn: true}}).filter(Boolean).sort((a, b) => b.dps - a.dps)} : null;
  const models = list.map(c => { const n = clone(m); putContender(kind, c)(n.characters[i]); return n; });
  if (!fit) return playFor(run, models, got);
  await fitAndPlay(run, models, k, false, (n, y, r) => { if (r !== undefined) { const z = y.characters[i]; got[n] = r; list[n].stand = [z.sands, z.goblet, z.circlet, z.free]; } });
}};
function drawRanks() {
  const box = $('ed-ranks');
  if (!box) return;
  const was = document.activeElement?.id, k = tabNow(), e = ed, x = e.model.characters.find(y => y.key === k);
  if (!x) return;
  const kinds = [['weapon', T('Weapons')], ...x.own ? [] : [['sets', T('Artifact sets')], ['mains', T('Main stats')]]];
  const askOf = kind => kind === 'mains' ? `mains:${k}` : `rank:${k}:${kind}` + (rankFit && !x.own ? ':fit' : '');
  const said = !trouble(e.model) && baseSays(e), known = kind => kind !== 'mains' && said?.ref && baseRows(said, x, kind).length > 1;
  const apart = said?.ref && !said.now && kinds.some(([kind]) => known(kind));
  const mineOnly = () => mine.weapons.length > 0 && h('button', {type: 'button', class: 'press', 'aria-pressed': String(rankMine), onclick: () => { rankMine = !rankMine; drawRanks(); }}, icon('user'), T('Mine'));
  const from = () => h('span', {class: 'chip base-chip'}, T('From the Base'));
  const part = ([kind, name]) => {
    const ask = askOf(kind), any = askedNow(e.id, ask)?.show() || answersOf(e.id)[ask]?.data, base = known(kind), alone = base && said.now && !any && !askedNow(e.id, ask) && !answersOf(e.id)[ask];
    const {data: r, run, old, head, notes} = askHead(ask, alone ? [name, ' ', from()] : name, kind === 'weapon' && (any || base) && mineOnly(), 'b',
      base && said.now ? kind === 'weapon' ? T('Calculate all {0}', contenders(x, kind).length) : rankFit ? T('Calculate for this team') : T('Calculate with these stats') : null, apart && base);
    // the Base's list: in place of the user's own answer until there is one, then folded under it
    if (alone) return h('div', {class: 'stack tight-stack'}, head, baseRanking(said, x, kind));
    const under = base && h('details', {class: 'from-base', open: baseOpen.has(kind), ontoggle: v => toggleTo(baseOpen, kind, v.target.open)}, h('summary', {id: `ed-base-${kind}`}, T('From the Base')), h('div', {class: 'stack tight-stack'}, baseRanking(said, x, kind)));
    const rows = r ? r.rows.filter(y => kind !== 'weapon' || !rankMine || y.own || wearsIt(x, kind, y)) : [], now = r?.rows.find(y => wearsIt(x, kind, y)), versus = now?.dps ?? e.result?.mean, top = rows[0]?.dps, some = rankAll.has(kind) ? rows : rows.filter((y, i) => i < 8 || y === now);
    const line = y => { const d = versus ? y.dps / versus - 1 : 0, on = y === now; return h('button', {type: 'button', id: `ed-row-${kind}-${y.key}-${y.refine || ''}`, class: 'step rank-line' + (on ? ' on' : ''), style: tint(k), disabled: !!old, title: on ? T('Now') : T('Use: {0}', kind === 'mains' ? y.stand.slice(0, 3).map(stat).join(', ') : weaponOrSet(kind, y.key)), onclick: () => { if (!on) edit1(k, putContender(kind, y)); }},
      kind === 'mains' ? h('span', {class: 'mains-row cut'}, y.stand.slice(0, 3).map(s => h('span', {class: 'row tight'}, statIcon(s), stat(s)))) : [h('span', {class: 'tile small-tile r' + (kind === 'sets' ? 5 : arms[y.key]?.rarity || 4)}, kind === 'sets' ? picture('sets', y.key + '_flower') || picture('sets', y.key + '_circlet') || icon('flower') : picture('weapons', y.key) || icon('blade')), h('span', {class: 'cut'}, weaponOrSet(kind, y.key), kind === 'weapon' && h('span', {class: 'dim num'}, ` R${y.refine}` + (y.level[0] < 90 ? `, ${T('Lv.')} ${y.level[0]}` : '')), y.own && [' ', icon('user', 'mine-mark')])],
      h('span', {class: 'num'}, int(y.dps), ' ', h('b', {class: on ? 'dim' : d > 0 ? 'good' : 'bad'}, on ? T('now') : versus ? (d > 0 ? '+' : '') + pct(d) : '')), h('i', {class: 'bar', style: `width:${top ? y.dps / top * 100 : 0}%`})); };
    return h('div', {class: 'stack tight-stack'}, head, notes,
      r ? [h('div', {class: 'rank-lines' + (old ? ' old' : ''), 'data-rows': kind}, some.map(line)), rows.length > 8 && h('button', {type: 'button', class: 'quiet', onclick: () => { toggle(rankAll, kind); drawRanks(); }}, rankAll.has(kind) ? T('Only the best') : T(r.cut ? 'Show the best {0}' : 'Show all: {0}', rows.length)), r.out > 0 && h('p', {class: 'dim small'}, T('Cannot play this rotation: {0}', r.out))]
        : !run && !base && !said?.loading && empty(kind === 'mains' ? T('Other sands, goblets and circlets, with the substats fitted to each.') : kind === 'sets' ? T('Every four-piece set with the same main stats and rolls.') : T('Every weapon the simulator knows, yours with their own refinement and level.')),
      under, said?.loading && h('div', {class: 'base-wait dim small', 'aria-busy': 'true'}, T('Loading…')));
  };
  box.replaceChildren(...[h('div', {class: 'row spread'}, h('h3', {}, T('What to replace it with')), (!said?.ref || kinds.some(([kind]) => answersOf(e.id)[askOf(kind)] || askedNow(e.id, askOf(kind)))) && h('span', {class: 'dim small'}, x.own || !rankFit ? T('Calculated here: the rest of the gear stays the same. A press puts it on.') : T('Calculated here: the stats of the character are fitted to each, the teammates stay the same. A press puts it on.')),
    !x.own && h('label', {class: 'check'}, h('input', {id: 'ed-rank-fit', type: 'checkbox', checked: rankFit, onchange: v => { rankFit = v.target.checked; drawRanks(); }}), T('Fit stats when calculating'))), said?.other && h('p', {class: 'small base-other'}, T(NOT_OF[said.other]), ' ', baseLink(said.id)),
    apart && h('p', {class: 'small base-other'}, T('The Base’s ranking, for its own gear. Different here: {0}', teamNames(said.differ)), ' ', baseLink(said.id)),
    said?.failed && h('p', {class: 'small base-other'}, T('The Base did not answer'), ' ', h('button', {type: 'button', onclick: said.failed}, T('Try again'))), h('div', {class: 'ranks-two'}, kinds.map(part))].filter(Boolean));
  // the numbers come after the press that asked for them
  if (was?.startsWith('ed-') && document.activeElement?.id !== was) $(was)?.focus({preventScroll: true});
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
const untried = new Set(); // whose trials were asked for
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
    Promise.all([baseTeam(id), baseTrials(id).catch(() => null)]).then(() => drawRanks(), () => { unreachable.add(id); drawRanks(); });
    return {loading: true};
  }
  // a team opened in the Base first may have come without them
  if (tried[id] === undefined && !untried.has(id)) { untried.add(id); baseTrials(id).then(() => drawRanks(), () => {}); }
  const r = baseRotation(d, m);
  if (!r) return {other: 'rotation', id};
  const no = other => ({other, id, r});
  let calcs = [...d.calcs, ...tried[id]?.calcs || []].filter(c => c.rotation === r.id && plays(c) && c.characters.length === m.characters.length);
  // a rotation that was never calculated has no ranking to speak of
  if (!calcs.length) return null;
  calcs = calcs.filter(c => c.energy === (m.dry ? 'none' : 'usual'));
  if (!calcs.length) return no('energy');
  if (m.hp) return no('hp');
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
  const ref = calcs.filter(c => !c.trial).sort((a, b) => others(a).length - others(b).length)[0];
  return {calcs, ref, differ: others(ref), id, r};
}
const NOT_OF = {rotation: 'The Base has a ranking for another rotation', energy: 'The Base has a ranking for other energy', hp: 'The Base has a ranking for an enemy at full HP', delay: 'The Base has a ranking for another input delay',
  cons: 'The Base has a ranking for other constellations', talents: 'The Base has a ranking for other talents', levels: 'The Base has a ranking for other levels',
  upgrades: 'The Base has a ranking for other upgrades'};
const rankedBy = (kind, y) => kind === 'sets' ? y.sets.map(p => p.key + p.count).sort().join() : [y.weapon, y.refine, y.arm || [90, 90]].join();
/** The best calculation for every weapon or sets of the character, the one that is on in place of the best of its own. */
function baseRows(said, x, kind) {
  const best = new Map([[rankedBy(kind, atCalc(said.ref, x)), said.ref]]);
  for (const c of said.calcs) {
    // a weapon outside the baseline is tried on one character and says nothing about the others
    if (c.trial && (kind !== 'weapon' || c.who !== teamKey(x.key))) continue;
    const k = rankedBy(kind, atCalc(c, x));
    if (!best.has(k)) best.set(k, c);
  }
  return [...best.values()].sort((a, b) => b.mean - a.mean);
}
/** Put on the whole build of a row: the gear of everyone, as it was calculated. */
function putBuild(c) {
  const e = ed, changed = e.model.characters.filter(x => ordered(BUILD.gear(atCalc(c, x))) !== ordered(BUILD.gear(x))).map(x => x.key);
  const step = change(m => {
    for (const x of m.characters) {
      const y = atCalc(c, x);
      for (const f of ['weapon', 'refine', 'params', 'sets', 'sands', 'goblet', 'circlet', 'free', 'arm']) if (y[f] === undefined) delete x[f]; else x[f] = clone(y[f]);
      delete x.picked;
    }
  });
  say(T('The whole build is on. Changed: {0}', teamNames(changed)), T('Undo'), () => takeBack(e, step));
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
      h('span', {class: 'cut'}, kind === 'sets' ? setsName(y) : weapon(y.weapon).name, kind === 'weapon' && h('span', {class: 'dim num'}, ` R${y.refine}`), owned(y) && [' ', icon('user', 'mine-mark')], (c.trial && kind === 'weapon' || also.length > 0) && h('span', {class: 'dim small also'}, [c.trial && kind === 'weapon' && T('outside the baseline'), ...also].filter(Boolean).join(', '))),
      h('span', {class: 'num'}, h('b', {class: on || !d && !worn ? 'dim' : d > 0 ? 'good' : 'bad'}, on ? T('now') : !worn && !d ? T(kind === 'sets' ? 'best' : 'best|weapon') : (d > 0 ? '+' : '') + pct(d))), h('i', {class: 'bar', style: `width:${c.mean / top * 100}%`}));
  };
  const some = rankAll.has(open) ? shown : shown.filter((c, i) => i < 8 || c === said.now), old = said.ref.engine !== meta.engine || said.ref.version !== meta.version;
  return [h('div', {class: 'rank-lines'}, some.map(line)),
    shown.length > 8 && h('button', {type: 'button', class: 'quiet', onclick: () => { toggle(rankAll, open); drawRanks(); }}, rankAll.has(open) ? T('Only the best') : T('Show all: {0}', shown.length)),
    h('p', {class: 'dim small'}, worn && [T('A press puts on the whole build'), '. '], kind === 'weapon' ? T('{0} weapons, some at two refinements. Stats are fitted again for each.', new Set(rows.map(c => atCalc(c, x).weapon)).size) : T('Stats are fitted again for each.'), old && ' ' + T('Counted by {0}, version {1}.', said.ref.engine, said.ref.version))];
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
      h('p', {class: 'dim small'}, [x.model.dry && T('no starting energy'), x.model.hp && T('the enemy’s HP runs out')].filter(Boolean).join(', '), x !== base && base.model.rounds.join() !== x.model.rounds.join() ? h('span', {class: 'changed'}, T('another rotation')) : '')); })));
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
