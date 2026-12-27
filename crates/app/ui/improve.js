'use strict';
// What to farm and what to level for one character of the open team, after the Improve tab of Stellar Optimizer
// (docs/interface.md). Every number is played: first one roll of every stat, then each slot with a good piece in it, the worn
// pieces at +20 and the most promising pieces of the inventory at +20. Loaded before base.js and uses its pieces when called.

const improved = new WeakMap(); // by team: {character: answer}
let improving = null;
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

async function improve(k) {
  const e = ed, m = pack(e.model), i = m.heroes.findIndex(x => x.key === k), x = m.heroes[i], list = piecesOf(e.model.heroes[i])?.list;
  if (!list) return;
  const run = improving = {done: 0, all: 0, e, k}, base = {...m, heroes: m.heroes.map(y => ({...y, own: y.own || asSums(y)}))}, key = flat(m) + e.lag;
  const ask = async model => { const [r] = await engineAsk({eval: {items: [model], lag: e.lag, rolls: 300, detail: false}}, 120); return r; };
  const dressed = next => { const y = clone(x); wearArtifacts(y, next); return {...base, heroes: base.heroes.map((z, n) => n === i ? y : z)}; };
  const instead = (old, piece) => [...list.filter(y => y !== old), piece];
  try {
    drawImprove();
    const was = await ask(base);
    if (was.error) throw new Error(explain(was.error));
    /** Play the models a few at a time: the gain of each, or nothing if it cannot be played. */
    const all = async models => {
      const out = [], left = models.map((_, n) => n);
      run.all += models.length;
      pool ||= makePool();
      await Promise.all(Array.from({length: Math.min(pool.n, left.length)}, async () => {
        while (left.length && improving === run) {
          const n = left.shift(), r = await ask(models[n]);
          out[n] = r.error || 2 * r.whole < r.each.length ? null : versus(r.each, was.each);
          run.done++;
          drawImprove();
        }
      }));
      return out;
    };
    const stats = [...TRY_STATS, ...DAMAGE.filter(d => list.some(y => y.mainStatKey === d)).map(d => GOOD_STAT[d])], size = s => HALF * (ROLL[GOOD_OF[s]] || 5.83);
    const rolls = await all(stats.map(s => { const y = clone(x), n = size(s); y.own[s] = (y.own[s] || 0) + (GOOD_OF[s].endsWith('_') ? n / 100 : n); return {...base, heroes: base.heroes.map((z, j) => j === i ? y : z)}; }));
    if (improving !== run) return;
    // the use of one roll, and of a whole piece by adding its stats up
    const gain = Object.fromEntries(stats.map((s, n) => [GOOD_OF[s], Math.max(0, rolls[n]?.[0] || 0)])), per = k => (gain[k] || 0) / size(GOOD_STAT[k]);
    const value = y => per(y.mainStatKey) * mainValue(y) + y.substats.reduce((a, s) => a + (s.key ? per(s.key) * s.value : 0), 0);
    const five = Object.keys(SLOT).map(s => list.find(y => y.slotKey === s)).filter(Boolean), raw = five.filter(y => y.rarity === 5 && y.level < 20);
    const spare = mine.artifacts.map((y, n) => n).filter(n => { const y = mine.artifacts[n]; return y.rarity === 5 && y.level < 20 && !list.includes(y) && !picking.out.has(pieceKey(y)) && (!y.location || wearer(y.location) === wearer(inSquad(k))); }).map(n => {
      const y = mine.artifacts[n], old = list.find(z => z.slotKey === y.slotKey), up = grown(y), next = instead(old, up);
      return {n, old, next, hope: value(up) - (old ? value(old) : 0), fits: suitsKept(list, next)};
    }).filter(y => y.fits && y.hope > 0).sort((a, b) => b.hope - a.hope).slice(0, 8);
    const got = await all([...five.map(y => dressed(instead(y, goodPiece(y, gain)))), ...raw.map(y => dressed(instead(y, grown(y)))), ...spare.map(y => dressed(y.next))]);
    if (improving !== run) return;
    const slots = five.map((y, n) => ({piece: y, good: got[n], up: raw.includes(y) ? got[five.length + raw.indexOf(y)] : null, best: goodPiece(y, gain).substats.map(s => s.key)})).sort((a, b) => (b.good?.[0] || 0) - (a.good?.[0] || 0));
    const level = spare.map((y, n) => ({key: pieceKey(mine.artifacts[y.n]), old: y.old, gain: got[five.length + raw.length + n]})).filter(y => y.gain && y.gain[0] > y.gain[1] && y.gain[0] >= .0005).sort((a, b) => b.gain[0] - a.gain[0]).slice(0, 6);
    improved.set(e, {...improved.get(e), [k]: {key, slots, level, stats: Object.entries(gain).filter(([, g]) => g >= .0005).sort((a, b) => b[1] - a[1])}});
  } finally {
    if (improving === run) improving = null;
    drawImprove();
  }
}
function drawImprove() {
  const box = $('ed-improve'), k = tabNow();
  if (!box) return;
  const e = ed, r = improved.get(e)?.[k], run = improving?.e === e && improving.k === k && improving, busy = improving && !run, can = !trouble(e.model) && !e.error, old = r && r.key !== flat(pack(e.model)) + e.lag, plus = g => (g[0] > 0 ? '+' : '') + pct(g[0]);
  const top = r?.slots[0]?.good?.[0] || 1, first = r?.slots[0], names = v => v.map(s => h('span', {class: 'row tight', title: stat(GOOD_STAT[s])}, statIcon(GOOD_STAT[s])));
  const slot = s => h('div', {class: 'step slot-line', style: tint(k)}, h('span', {class: 'tile small-tile r' + s.piece.rarity}, setPicture(s.piece)), h('span', {class: 'cut'}, T(SLOT[s.piece.slotKey]), h('span', {class: 'dim num'}, ` +${s.piece.level} · CV ${point(critOf(s.piece).toFixed(1))}`), s.up && h('span', {class: 'num ' + (s.up[0] > s.up[1] ? 'good' : 'dim')}, ' ', T('at +20: {0}', plus(s.up)))),
    h('b', {class: 'num ' + (s.good && s.good[0] > s.good[1] ? 'good' : 'dim')}, s.good ? plus(s.good) : '—'), h('i', {class: 'bar', style: `width:${Math.max(0, Math.min(1, (s.good?.[0] || 0) / top)) * 100}%`}));
  const spare = y => { const i = mine.artifacts.findIndex(z => pieceKey(z) === y.key); return i < 0 ? null : pieceCard(i, {open: {name: T('Edit the artifact'), on: () => editPiece(i, {done: drawImprove})}, more: h('div', {class: 'gear-bar still'}, h('span', {class: 'dim'}, T('at +20 on average')), h('b', {class: 'num good'}, plus(y.gain)))}); };
  const cards = r?.level.map(spare).filter(Boolean) || [];
  box.replaceChildren(...[h('div', {class: 'row spread'}, h('h3', {}, T('What to farm and level')), h('div', {class: 'row'}, run ? [h('span', {class: 'dim num', 'aria-live': 'polite'}, run.all ? T('{0} of {1}', run.done, run.all) : ''), h('button', {type: 'button', onclick: () => { improving = null; drawImprove(); }}, T('Stop'))]
    : (!r || old) && h('button', {id: 'ed-improve-go', type: 'button', disabled: !can || !!busy, onclick: guard(() => improve(k))}, icon('sort'), r ? T('Calculate again') : T('Calculate')))),
    !r && !run && empty(T('Finds the weakest slot and the artifacts of the inventory worth leveling to +20. Every number is played in the same 300 fights.')),
    old && !run && h('p', {class: 'warn small'}, T('The team has changed since: these numbers are for the earlier version.')),
    r && h('div', {class: 'improve' + (old ? ' old' : '')}, h('div', {class: 'stack tight-stack'}, first?.good && first.good[0] > first.good[1] ? h('p', {}, T('Farm first: '), h('b', {}, T(SLOT[first.piece.slotKey])), '. ', T('Look for'), ' ', names(first.best)) : h('p', {}, T('A good piece would add nothing noticeable: the artifacts are good already.')), r.slots.map(slot),
        h('p', {class: 'dim small', title: T('Same set and main stat, +20, eight average rolls in the four most useful substats.')}, T('On the right is what a good piece of the same set and main stat would add.'))),
      h('div', {class: 'stack tight-stack'}, h('p', {}, h('b', {}, T('Worth leveling')), ' ', h('span', {class: 'dim'}, T('among those nobody wears, with the same set bonuses'))), cards.length ? h('div', {class: 'cards'}, cards) : empty(T('Nothing in the inventory is likely to be better at +20.'))))].filter(Boolean));
}
