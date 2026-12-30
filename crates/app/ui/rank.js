'use strict';
// Rankings of equipment by the team's damage: every weapon and set for a character of the open team, and the artifacts of the
// inventory for one slot; and own teams side by side. After the equipment rankings of Stellar Optimizer (docs/interface.md).
// Loaded before base.js and uses its pieces when called.

let rankMine = false, rankAll = new Set();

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
  const part = ([kind, name]) => {
    const ask = `rank:${k}:${kind}`, any = askedNow(e.id, ask)?.show() || answersOf(e.id)[ask]?.data, {data: r, run, old, head, notes} = askHead(ask, name, kind === 'weapon' && any && mine.weapons.length > 0 && h('button', {type: 'button', class: 'press', 'aria-pressed': String(rankMine), onclick: () => { rankMine = !rankMine; drawRanks(); }}, icon('user'), T('Mine')), 'b');
    const rows = r ? r.rows.filter(y => kind === 'sets' || !rankMine || y.own || wearsIt(x, kind, y)) : [], now = r?.rows.find(y => wearsIt(x, kind, y)), base = now?.dps ?? e.result?.mean, top = rows[0]?.dps, some = rankAll.has(kind) ? rows : rows.slice(0, 8);
    const line = y => { const d = base ? y.dps / base - 1 : 0, on = y === now; return h('button', {type: 'button', class: 'step rank-line' + (on ? ' on' : ''), style: tint(k), disabled: !!old, title: on ? T('Now') : T('Use: {0}', weaponOrSet(kind, y.key)), onclick: () => { if (!on) edit1(k, putContender(kind, y)); }},
      h('span', {class: 'tile small-tile r' + (kind === 'sets' ? 5 : arms[y.key]?.rarity || 4)}, kind === 'sets' ? picture('sets', y.key + '_flower') || picture('sets', y.key + '_circlet') || icon('flower') : picture('weapons', y.key) || icon('blade')), h('span', {class: 'cut'}, weaponOrSet(kind, y.key), kind === 'weapon' && h('span', {class: 'dim num'}, ` R${y.refine}` + (y.level[0] < 90 ? `, ${T('Lv.')} ${y.level[0]}` : '')), y.own && [' ', icon('user', 'mine-mark')]),
      h('span', {class: 'num'}, int(y.dps), ' ', h('b', {class: on ? 'dim' : d > 0 ? 'good' : 'bad'}, on ? T('now') : base ? (d > 0 ? '+' : '') + pct(d) : '')), h('i', {class: 'bar', style: `width:${top ? y.dps / top * 100 : 0}%`})); };
    return h('div', {class: 'stack tight-stack'}, head, notes,
      r ? [h('div', {class: 'rank-lines' + (old ? ' old' : ''), 'data-rows': true}, some.map(line)), rows.length > 8 && h('button', {type: 'button', class: 'quiet', onclick: () => { toggle(rankAll, kind); drawRanks(); }}, rankAll.has(kind) ? T('Only the best') : T(r.cut ? 'Show the best {0}' : 'Show all: {0}', rows.length)), r.out > 0 && h('p', {class: 'dim small'}, T('Cannot play this rotation: {0}', r.out))]
        : !run && empty(kind === 'sets' ? T('Every four-piece set with the same main stats and rolls.') : T('Every weapon the simulator knows, yours with their own refinement and level.')));
  };
  box.replaceChildren(h('div', {class: 'row spread'}, h('h3', {}, T('What to replace it with')), h('span', {class: 'dim small'}, T('The rest of the gear stays the same. A press puts it on.'))), h('div', {class: 'ranks-two'}, kinds.map(part)));
}
const weaponOrSet = (kind, key) => kind === 'sets' ? setName(key) : weapon(key).name;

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
