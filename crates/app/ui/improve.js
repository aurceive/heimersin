'use strict';
// What to farm and what to level for one character of the open team, after the Improve tab of Stellar Optimizer
// (docs/interface.md). Every number is played: first one roll of every stat, then each slot with a good piece in it, the worn
// pieces at +20 and the most promising pieces of the inventory at +20. Loaded before base.js and uses its pieces when called.

const TRY_STATS = [...STEP_STATS, 'hp', 'atk', 'def'], UPGRADES = [3, 3, 1, 1]; // rolls of a good piece, its best stat first

/** An unfinished five-star piece as it will be at +20 on average: every line is equally likely to grow. A line it does not have yet
    could be anything, so it is not counted. */
function grown(x) {
  const lines = x.substats.filter(s => s.key), left = 5 - Math.floor(x.level / 4) - Math.max(0, 4 - lines.length), n = Math.max(0, left) / 4;
  return {...x, level: 20, substats: lines.map(s => ({...s, value: s.value + (ROLL[s.key] ? n * HALF * ROLL[s.key] : 0)}))};
}
/** The same piece with the four most useful substats and eight average rolls in them; `gain` is the use of one roll. */
const goodPiece = (x, gain) => ({...x, rarity: 5, level: 20, substats: SUBS.filter(k => k !== x.mainStatKey).sort((a, b) => (gain[b] || 0) - (gain[a] || 0)).slice(0, 4).map((key, i) => ({key, value: UPGRADES[i] * HALF * ROLL[key]}))});
/** Do the known set bonuses survive the change? */
const suitsKept = (list, next) => {
  const count = v => { const n = {}; for (const x of v) n[low(x.setKey)] = (n[low(x.setKey)] || 0) + 1; return n; }, a = count(list), b = count(next);
  return Object.entries(a).every(([k, n]) => (n > 3 ? 4 : n > 1 ? 2 : 0) <= (b[k] || 0));
};

QUESTIONS.improve = {group: 'improve', title: ([k]) => `${T('What to farm and level')}, ${character(k).name}`, box: 'ed-improve', tab: ([k]) => k, key: e => flat(played(e.model)) + e.lag, stock: () => 'artifacts', draw: () => drawImprove(), work: async (run, [k]) => {
  const e = run.e, m = played(e.model), i = m.characters.findIndex(x => x.key === k), x = m.characters[i], list = piecesOf(e.model.characters.find(x => x.key === k))?.list;
  if (!list) return;
  const base = {...m, characters: m.characters.map(y => ({...y, own: y.own || asSums(y)}))};
  const dressed = next => { const y = clone(x); wearArtifacts(y, next); return {...base, characters: base.characters.map((z, n) => n === i ? y : z)}; };
  const instead = (old, piece) => [...list.filter(y => y !== old), piece];
  await playBase(run, base);
  /** The gain of each model, or nothing if it cannot be played. */
  const all = (models, out) => { run.all += models.length; return playFor(run, models, out); };
  const stats = [...TRY_STATS, ...DAMAGE.filter(d => list.some(y => y.mainStatKey === d)).map(d => GOOD_STAT[d])], size = s => HALF * (ROLL[GOOD_OF[s]] || 5.83);
  const rolls = await all(stats.map(s => { const y = clone(x), n = size(s); y.own[s] = (y.own[s] || 0) + (GOOD_OF[s].endsWith('_') ? n / 100 : n); return {...base, characters: base.characters.map((z, j) => j === i ? y : z)}; }));
  if (run.stop) return;
  // the use of one roll, and of a whole piece by adding its stats up
  const gain = Object.fromEntries(stats.map((s, n) => [GOOD_OF[s], Math.max(0, rolls[n]?.gain[0] || 0)])), per = k => (gain[k] || 0) / size(GOOD_STAT[k]);
  const value = y => per(y.mainStatKey) * mainValue(y) + y.substats.reduce((a, s) => a + (s.key ? per(s.key) * s.value : 0), 0);
  const five = Object.keys(SLOT).map(s => list.find(y => y.slotKey === s)).filter(Boolean), raw = five.filter(y => y.rarity === 5 && y.level < 20);
  const spare = mine.artifacts.map((y, n) => n).filter(n => { const y = mine.artifacts[n]; return y.rarity === 5 && y.level < 20 && !list.includes(y) && !picking.out.has(pieceKey(y)) && (!y.location || wearer(y.location) === wearer(teamKey(k))); }).map(n => {
    const y = mine.artifacts[n], old = list.find(z => z.slotKey === y.slotKey), up = grown(y), next = instead(old, up);
    return {key: pieceKey(y), old, next, hope: value(up) - (old ? value(old) : 0), fits: suitsKept(list, next)};
  }).filter(y => y.fits && y.hope > 0).sort((a, b) => b.hope - a.hope).slice(0, 8);
  const got = [], gained = n => got[n]?.gain;
  // the slots are ready one by one, the artifacts to level after them
  run.show = () => {
    if (!got.length) return null;
    const slots = five.map((y, n) => ({piece: y, good: gained(n), up: raw.includes(y) ? gained(five.length + raw.indexOf(y)) : null, best: goodPiece(y, gain).substats.map(s => s.key)})).filter((s, n) => got[n] !== undefined).sort((a, b) => (b.good?.[0] || 0) - (a.good?.[0] || 0));
    const level = spare.map((y, n) => ({key: y.key, old: y.old, gain: gained(five.length + raw.length + n)})).filter(y => y.gain && y.gain[0] > y.gain[1] && y.gain[0] >= .0005).sort((a, b) => b.gain[0] - a.gain[0]).slice(0, 6);
    return {slots, level, ready: five.every((_, n) => got[n] !== undefined)};
  };
  await all([...five.map(y => dressed(instead(y, goodPiece(y, gain)))), ...raw.map(y => dressed(instead(y, grown(y)))), ...spare.map(y => dressed(y.next))], got);
}};
function drawImprove() {
  const box = $('ed-improve');
  if (!box) return;
  const k = tabNow(), {data: r, run, old, full, head, notes} = askHead('improve:' + k, T('What to farm and level'), null, 'h3'), plus = g => (g[0] > 0 ? '+' : '') + pct(g[0]);
  const top = r?.slots[0]?.good?.[0] || 1, first = r?.slots[0], names = v => v.map(s => h('span', {class: 'row tight', title: stat(GOOD_STAT[s])}, statIcon(GOOD_STAT[s])));
  const slot = s => h('div', {class: 'step slot-line', style: tint(k)}, h('span', {class: 'tile small-tile r' + s.piece.rarity}, setPicture(s.piece)), h('span', {class: 'cut'}, T(SLOT[s.piece.slotKey]), h('span', {class: 'dim num'}, ` +${s.piece.level} · CV ${point(critOf(s.piece).toFixed(1))}`), s.up && h('span', {class: 'num ' + (s.up[0] > s.up[1] ? 'good' : 'dim')}, ' ', T('at +20: {0}', plus(s.up)))),
    h('b', {class: 'num ' + (s.good && s.good[0] > s.good[1] ? 'good' : 'dim')}, s.good ? plus(s.good) : '—'), h('i', {class: 'bar', style: `width:${Math.max(0, Math.min(1, (s.good?.[0] || 0) / top)) * 100}%`}));
  const spare = y => { const i = mine.artifacts.findIndex(z => pieceKey(z) === y.key); return i < 0 ? null : pieceCard(i, {open: {name: T('Edit the artifact'), on: () => editPiece(i, {done: drawImprove})}, more: h('div', {class: 'gear-bar still'}, h('span', {class: 'dim'}, T('at +20 on average')), h('b', {class: 'num good'}, plus(y.gain)))}); };
  const cards = r?.level.map(spare).filter(Boolean) || [];
  box.replaceChildren(...[head,
    !r && !run && empty(T('Finds the weakest slot and the artifacts of the inventory worth leveling to +20. Every number is played in the same 300 fights.')),
    ...notes,
    r && h('div', {class: 'improve' + (old ? ' old' : ''), 'data-rows': true}, h('div', {class: 'stack tight-stack'}, r.ready && (first?.good && first.good[0] > first.good[1] ? h('p', {}, T('Farm first: '), h('b', {}, T(SLOT[first.piece.slotKey])), '. ', T('Look for'), ' ', names(first.best)) : h('p', {}, T('A good piece would add nothing noticeable: the artifacts are good already.'))), r.slots.map(slot),
        h('p', {class: 'dim small', title: T('Same set and main stat, +20, eight average rolls in the four most useful substats.')}, T('On the right is what a good piece of the same set and main stat would add.'))),
      (full || cards.length > 0) && h('div', {class: 'stack tight-stack'}, h('p', {}, h('b', {}, T('Worth leveling')), ' ', h('span', {class: 'dim'}, T('among those nobody wears, with the same set bonuses'))), cards.length ? h('div', {class: 'cards'}, cards) : full && empty(T('Nothing in the inventory is likely to be better at +20.'))))].filter(Boolean));
}
