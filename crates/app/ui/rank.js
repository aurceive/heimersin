'use strict';
// Rankings of equipment by the team's damage: every weapon and set for a character of the open team, and the artifacts of the
// inventory for one slot; and own teams side by side. After the equipment rankings of Stellar Optimizer (docs/interface.md).
// Loaded before base.js and uses its pieces when called.

const ranked = new WeakMap(); // by team: {character + kind: answer}
let ranking = null, rankMine = false, rankAll = new Set();

/** The rest of the team: a ranking stays true while only the ranked thing itself changes. */
const rankKey = (k, kind) => { const m = played(ed.model), x = m.characters.find(x => x.key === k); for (const f of kind === 'weapon' ? ['weapon', 'refine', 'arm', 'params'] : ['sets']) x[f] = 0; return JSON.stringify(m) + ed.lag; };
/** The best copy of a weapon among the owned ones. */
const bestArm = w => mine.weapons.filter(x => low(x.key) === w).sort((a, b) => b.refinement - a.refinement || b.level - a.level)[0];
/** What to try: {key, name, put(x)}. Owned weapons have their own refinement and level, the rest are at 90. */
function contenders(x, kind) {
  if (kind === 'sets') return meta.sets.map(s => ({key: s.key, name: s.name, put: y => { y.sets = [{key: s.key, count: 4}]; }}));
  return meta.weapons.filter(w => w.class === pick[x.key].class).map(w => {
    const got = bestArm(w.key), refine = got?.refinement ?? w.refine;
    return {key: w.key, name: w.name, refine, own: !!got, level: got ? levelOf(got) : [90, 90], put: y => { Object.assign(y, {weapon: w.key, refine, params: clone(w.params)}); setLevel(y, 'arm', got ? levelOf(got) : [90, 90]); }};
  });
}
const wearsIt = (x, kind, r) => kind === 'sets' ? x.sets.length === 1 && x.sets[0].key === r.key && x.sets[0].count > 3 : x.weapon === r.key && x.refine === r.refine && (x.arm || [90, 90]) + '' === r.level + '';
async function rank(k, kind) {
  const e = ed, m = played(e.model), i = m.characters.findIndex(x => x.key === k), key = rankKey(k, kind), list = contenders(m.characters[i], kind), run = ranking = {done: 0, all: list.length, e, k, kind};
  try {
    drawRanks();
    const got = await playMany(list.map(c => { const n = clone(m); c.put(n.characters[i]); return n; }), e.lag, () => ranking === run, () => { run.done++; drawRanks(); });
    if (ranking === run) ranked.set(e, {...ranked.get(e), [k + kind]: {key, out: got.filter(r => !r).length, rows: list.map((c, n) => got[n] && {...c, dps: got[n].mean}).filter(Boolean).sort((a, b) => b.dps - a.dps)}});
  } finally {
    if (ranking === run) ranking = null;
    drawRanks();
  }
}
function drawRanks() {
  const box = $('ed-ranks'), k = tabNow(), e = ed, x = e?.model.characters.find(y => y.key === k);
  if (!box || !x) return;
  const can = !trouble(e.model) && !e.error, kinds = [['weapon', T('Weapons')], ...x.own ? [] : [['sets', T('Artifact sets')]]];
  const part = ([kind, name]) => {
    const r = ranked.get(e)?.[k + kind], run = ranking?.e === e && ranking.k === k && ranking.kind === kind && ranking, old = r && r.key !== rankKey(k, kind);
    const rows = r ? r.rows.filter(y => kind === 'sets' || !rankMine || y.own || wearsIt(x, kind, y)) : [], now = r?.rows.find(y => wearsIt(x, kind, y)), base = now?.dps ?? e.result?.mean, top = rows[0]?.dps, some = rankAll.has(kind) ? rows : rows.slice(0, 8);
    const line = y => { const d = base ? y.dps / base - 1 : 0, on = y === now; return h('button', {type: 'button', class: 'step rank-line' + (on ? ' on' : ''), style: tint(k), disabled: !!old, title: on ? T('Now') : T('Use: {0}', y.name), onclick: () => { if (!on) edit1(k, y.put); }},
      h('span', {class: 'tile small-tile r' + (kind === 'sets' ? 5 : arms[y.key]?.rarity || 4)}, kind === 'sets' ? picture('sets', y.key + '_flower') || picture('sets', y.key + '_circlet') || icon('flower') : picture('weapons', y.key) || icon('blade')), h('span', {class: 'cut'}, weaponOrSet(kind, y.key), kind === 'weapon' && h('span', {class: 'dim num'}, ` R${y.refine}` + (y.level[0] < 90 ? `, ${T('Lv.')} ${y.level[0]}` : '')), y.own && [' ', icon('user', 'mine-mark')]),
      h('span', {class: 'num'}, int(y.dps), ' ', h('b', {class: on ? 'dim' : d > 0 ? 'good' : 'bad'}, on ? T('now') : (d > 0 ? '+' : '') + pct(d))), h('i', {class: 'bar', style: `width:${top ? y.dps / top * 100 : 0}%`})); };
    return h('div', {class: 'stack tight-stack'}, h('div', {class: 'row spread'}, h('b', {}, name), h('div', {class: 'row'}, kind === 'weapon' && r && mine.weapons.length > 0 && h('button', {type: 'button', class: 'press', 'aria-pressed': String(rankMine), onclick: () => { rankMine = !rankMine; drawRanks(); }}, icon('user'), T('Mine')),
        run ? [h('span', {class: 'dim num', 'aria-live': 'polite'}, T('{0} of {1}', run.done, run.all)), h('button', {type: 'button', onclick: () => { ranking = null; drawRanks(); }}, T('Stop'))] : (!r || old) && h('button', {id: 'ed-rank-' + kind, type: 'button', disabled: !can || !!ranking, onclick: guard(() => rank(k, kind))}, icon('sort'), r ? T('Calculate again') : T('Calculate')))),
      old && !run && h('p', {class: 'warn small'}, T('The team has changed since: these numbers are for the earlier version.')),
      r ? [h('div', {class: 'rank-lines' + (old ? ' old' : '')}, some.map(line)), rows.length > 8 && h('button', {type: 'button', class: 'quiet', onclick: () => { toggle(rankAll, kind); drawRanks(); }}, rankAll.has(kind) ? T('Only the best') : T('Show all: {0}', rows.length)), r.out > 0 && h('p', {class: 'dim small'}, T('Cannot play this rotation: {0}', r.out))]
        : !run && empty(kind === 'sets' ? T('Every four-piece set with the same main stats and rolls.') : T('Every weapon the simulator knows, yours with their own refinement and level.')));
  };
  box.replaceChildren(h('div', {class: 'row spread'}, h('h3', {}, T('What to replace it with')), h('span', {class: 'dim small'}, T('The rest of the gear stays the same. A press puts it on.'))), h('div', {class: 'ranks-two'}, kinds.map(part)));
}
const weaponOrSet = (kind, key) => kind === 'sets' ? setName(key) : weapon(key).name;

// ---------------------------------------------------------------------------------------------
// Artifacts of one slot

/** The team's damage with each of these artifacts (numbers in the inventory) in the slot: a map of gains against now. */
async function slotGains(k, slot, five, list, going, step) {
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
    const got = await playMany(need.map(x => x.model), lag, () => t === turn && $('dialog').open, () => {});
    need.forEach((x, i) => { if (got[i] !== undefined) fights.set(x.id, got[i]); });
    if (t === turn) draw();
  });
  const add = h('button', {type: 'button', 'aria-haspopup': 'true', onclick: b => openMenu(b.currentTarget, playable.map(x => ({text: x.name, note: x.rating ? int(x.rating.mean) : '', now: chosen.has(x.id), on: () => { if (!chosen.delete(x.id)) { if (chosen.size > 5) return say(T('No more than six at once.')); chosen.add(x.id); } count(); }})), {label: T('Teams'), search: T('Name')})}, icon('team'), T('Choose teams'), icon('down'));
  dialog(dialogHead(T('Compare teams')), h('div', {class: 'row spread'}, h('span', {class: 'dim'}, T('All of them play the same 300 fights. What differs from the best one is outlined.')), add), box);
  $('dialog').classList.add('wide-dialog');
  count();
}
