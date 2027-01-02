'use strict';
// What if: how often each character should burst, the damage with artifacts of other levels, what to pull for, and who else
// could play in the team. After the burst scenarios, the artifact benchmarks, the investment comparison and the generated
// combinations of Stellar Optimizer (docs/interface.md). Every number is played in the same 300 fights.
// Loaded before base.js and uses its pieces when called.

// They share the engine of answers.js.

/** Whether the questions about the whole team are on the screen. */
const asksNow = () => tabNow() === 'analysis' && ed.model.rounds.some(c => c.trim());

const trial = (name, title, more) => { QUESTIONS[name] = {title: () => T(title), box: 'ed-' + name, tab: () => 'analysis', key: e => flat(played(e.model)) + e.lag, ...more}; };
/** A gain against now: coloured only when it is larger than its error. */
const gainText = g => g ? h('b', {class: 'num ' + (Math.abs(g[0]) < .0005 ? 'dim' : g[0] > g[1] ? 'good' : g[0] < -g[1] ? 'bad' : 'dim'), title: `± ${pct(g[1])}`}, (g[0] > 0 ? '+' : '') + pct(g[0])) : h('span', {class: 'dim', title: T('Cannot be played: not enough energy or something the simulator lacks.')}, '—');

// ---------------------------------------------------------------------------------------------
// How often to burst

const OFTEN = [[1, 'Every round'], [2, 'Every 2nd'], [3, 'Every 3rd'], [0, 'Never']];
const isBurst = a => partsOf(a)?.w === 'burst';
/** The turns of a round if nothing in it stands under a condition of its own; an action such as `burst?(odd)` is a part of its turn. */
const flatTurns = c => { const v = treeOf(c); return v?.some(x => branchesOf(x).length || x.call) ? null : v; };
const castsIn = (v, k) => v.some(t => t.who === k && t.acts.some(isBurst));
/** The rounds of "every `n`th", from the first one, as an action has them. */
const OFTEN_IN = {2: ['odd', 'even'], 3: ['1+4', '2+5', '3+6']};
/** The same rotation with the bursts of `k` in every `n`th round, or in none. The rounds stay the same text: which of them have the burst is a condition on it.
    A missing burst is put where another round has it. A first round written apart is round 1 for sure and needs no condition. */
function burstsIn(rounds, k, n, from = 0) {
  const trees = rounds.map(flatTurns), sample = trees.findLast(v => castsIn(v, k)) || [], at = sample.findIndex(t => t.who === k && t.acts.some(isBurst)), nth = sample.slice(0, at).filter(t => t.who === k).length;
  return trees.map((v, i) => {
    if (n && !castsIn(v, k)) {
      const act = sample[at].acts.find(isBurst), spot = sample[at].acts.findIndex(isBurst), turn = v.filter(t => t.who === k)[nth];
      if (turn) turn.acts.splice(spot, 0, act); else v.splice(Math.min(at, v.length), 0, {who: k, acts: [act]});
    }
    const gate = i || rounds[0] === rounds[1] ? OFTEN_IN[n]?.[from] || '' : '';
    // a burst that already asks for something else of the fight goes on asking if it is to be in every round
    const often = a => { const x = partsOf(a); return x.w !== 'burst' || !gate && !isRounds(x.gate) ? a : joinParts({...x, soft: true, time: '', gate}); };
    for (const t of v) if (t.who === k) t.acts = n ? t.acts.map(a => partsOf(a) ? often(a) : a) : t.acts.filter(a => !isBurst(a));
    // every round needs a skill or a burst of everyone
    if (!n && !v.some(t => t.who === k && t.acts.some(a => partsOf(a)?.w === 'skill'))) v.find(t => t.who === k)?.acts.unshift('skill');
    return codeOf(v.filter(t => t.who !== k || t.acts.length));
  });
}
const sameRotation = (a, b) => a.every((c, i) => codeOf(treeOf(c)) === codeOf(treeOf(b[i])));
const isOften = (rounds, k, n) => (OFTEN_IN[n] || ['']).some((_, from) => sameRotation(burstsIn(rounds, k, n, from), rounds));
const bursters = m => { const v = m.rounds.map(flatTurns); return v.every(x => x?.length) ? m.characters.map(x => x.key).filter(k => v.some(x => castsIn(x, k))) : []; };

trial('bursts', 'How often to burst', {tab: () => 'rotation', draw: () => drawBursts(), work: async run => {
  const now = run.e.model, m = played(now), list = [], got = [];
  for (const k of bursters(now)) for (const [n] of OFTEN) {
    const rounds = burstsIn(now.rounds, k, n);
    if (!isOften(now.rounds, k, n)) list.push({k, n, model: played({...now, rounds})});
  }
  run.all = list.length;
  run.show = () => got.length ? {rows: list.map(({k, n}, i) => got[i] !== undefined && {k, n, gain: got[i]?.gain}).filter(Boolean)} : null;
  await playBase(run, m);
  await playFor(run, list.map(x => x.model), got);
}});
function drawBursts() {
  const box = $('ed-bursts');
  if (!box) return;
  const who = bursters(ed.model), x = askHead('bursts', T('How often to burst')), best = Math.max(0, ...(x.data?.rows || []).filter(y => y.gain && y.gain[0] > y.gain[1]).map(y => y.gain[0]));
  box.hidden = !who.length;
  const cell = (k, [n, name]) => {
    const now = isOften(ed.model.rounds, k, n), y = x.data?.rows.find(y => y.k === k && y.n === n);
    return h('button', {type: 'button', id: `ed-often-${k}-${n}`, class: 'try' + (y?.gain && y.gain[0] === best && best && !x.old ? ' best' : ''), 'aria-pressed': String(now), onclick: () => { if (!now) change(m => { m.rounds = burstsIn(m.rounds, k, n); }); $(`ed-often-${k}-${n}`)?.focus(); }}, h('span', {}, T(name)), now ? h('span', {class: 'dim'}, T('now')) : y && gainText(y.gain));
  };
  box.replaceChildren(...[x.head, h('p', {class: 'dim small'}, T('A press rewrites the bursts. One that is not in every round is written as Q?(odd) and is skipped where it is not ready. The energy is counted, so a rarer burst also needs less energy recharge.')), ...x.notes,
    h('div', {class: 'tries' + (x.old ? ' old' : ''), 'data-rows': true}, who.map(k => h('div', {class: 'try-row', style: tint(k)}, h('span', {class: 'try-who'}, face(k, 'round'), h('b', {class: 'cut'}, character(k).name)), OFTEN.map(o => cell(k, o)))))].filter(Boolean));
}

// ---------------------------------------------------------------------------------------------
// Artifacts of other levels

/** Average rolls to place freely, on top of two in every substat. The middle one is what the teams of the Base wear. */
const GEAR_LEVELS = [[10, 'Casual'], [20, 'Good'], [30, 'Great']], ROLL_STEP = 5;
/** How many free rolls one stat may hold: at 20 in all it is two for every artifact, as in the Base. */
const roomAt = (x, i, all) => Math.round(room(x, i) * Math.max(1, all / ROLLS));

trial('levels', 'How good the artifacts are', {draw: () => drawLevels(), work: async run => {
  const m = played(run.e.model), base = {...m, characters: m.characters.map(x => ({...x, own: x.own || asSums(x)}))}, who = m.characters.map((x, i) => i).filter(i => m.characters[i].own);
  const wearing = (i, free) => { const y = clone(m.characters[i]); y.own = asSums({...y, free}); return {...base, characters: base.characters.map((z, n) => n === i ? y : z)}; };
  const most = GEAR_LEVELS.at(-1)[0], steps = most / ROLL_STEP, picks = STEP_STATS.map(s => meta.subs.indexOf(s)), rolls = who.map(() => Array(meta.subs.length).fill(0)), kept = who.map(() => ({0: Array(meta.subs.length).fill(0)})), useful = who.map(() => picks);
  run.all = who.length * (steps * picks.length + GEAR_LEVELS.length) + 1;
  await playBase(run, base);
  run.done++;
  // five rolls at a time go where they add the most
  for (let n = 1; n <= steps && !run.stop; n++) {
    const list = who.flatMap((i, w) => useful[w].filter(s => rolls[w][s] < roomAt(m.characters[i], s, n * ROLL_STEP)).map(s => { const free = [...rolls[w]]; free[s] += Math.max(0, Math.min(ROLL_STEP, roomAt(m.characters[i], s, n * ROLL_STEP) - free[s])); return {i, w, s, free}; }));
    run.all = run.done + list.length + (steps - n) * useful.reduce((a, v) => a + v.length, 0) + 3 * who.length * GEAR_LEVELS.length;
    const got = await playFor(run, list.map(x => wearing(x.i, x.free)));
    if (run.stop) return;
    who.forEach((_, w) => {
      const order = list.map((x, j) => ({...x, v: got[j]?.mean ?? -1})).filter(x => x.w === w).sort((a, b) => b.v - a.v);
      // a stat that adds little beside the others is not tried again; energy recharge comes in jumps, so it is always tried and
      // the others are not measured by it
      const rest = order.filter(x => meta.subs[x.s] !== 'er').map(x => x.v), low = Math.min(...rest), top = Math.max(...rest);
      if (n === 1) useful[w] = order.filter(x => meta.subs[x.s] === 'er' || top <= low || x.v - low >= .2 * (top - low)).map(x => x.s);
      let left = n * ROLL_STEP - rolls[w].reduce((a, b) => a + b);
      // what the best stat has no room for goes to the next one
      for (const x of order) for (const s of picks) { const add = Math.min(left, x.free[s] - rolls[w][s]); if (add > 0) { rolls[w][s] += add; left -= add; } }
      kept[w][n * ROLL_STEP] = [...rolls[w]];
    });
  }
  if (run.stop) return;
  // a burst every round may need more recharge than one step gives, so each level is also played with one and two steps of it first
  const er = meta.subs.indexOf('er'), charged = (w, l, more) => { const free = [...kept[w][l - more]]; free[er] += more; return free; };
  const last = who.flatMap((i, w) => GEAR_LEVELS.flatMap(([l]) => [0, ROLL_STEP, 2 * ROLL_STEP].map(more => ({i, l, free: charged(w, l, more)})).filter(x => x.free[er] <= roomAt(m.characters[i], er, l))));
  run.all = run.done + last.length;
  const got = [];
  run.show = () => got.length ? {rows: who.map(i => ({k: m.characters[i].key, levels: GEAR_LEVELS.map(([l]) => last.map((x, j) => got[j] !== undefined && {...x, gain: got[j]?.gain}).filter(x => x && x.i === i && x.l === l).sort((a, b) => (b.gain?.[0] ?? -1) - (a.gain?.[0] ?? -1))[0]).filter(Boolean)}))} : null;
  await playFor(run, last.map(x => wearing(x.i, x.free)), got);
}});
function drawLevels() {
  const box = $('ed-levels');
  if (!box) return;
  const who = ed.model.characters.filter(x => x.own);
  box.hidden = !asksNow() || !who.length;
  if (box.hidden) return;
  const x = askHead('levels', T('How good the artifacts are'));
  /** The highest level the worn artifacts are not worse than. */
  const reached = v => GEAR_LEVELS.findLast(([l]) => { const g = v.find(y => y.l === l)?.gain; return g && g[0] <= g[1]; })?.[1];
  const row = y => { const at = reached(y.levels); return h('div', {class: 'try-row', style: tint(y.k)}, h('a', {class: 'try-who', href: deskLink(ed.id, y.k)}, face(y.k, 'round'), h('b', {class: 'cut'}, character(y.k).name)),
    GEAR_LEVELS.map(([l, n]) => { const z = y.levels.find(z => z.l === l); if (!z) return h('span', {class: 'try'}, h('span', {}, T(n)), h('span', {class: 'dim'}, '…')); const name = GEAR_LEVELS.find(([l]) => l === z.l)[1], put = z.free.map((n, i) => n && `${stat(meta.subs[i])} ${n}`).filter(Boolean).join(', '); return h('span', {class: 'try' + (at === name ? ' best' : ''), title: T('Free rolls') + ': ' + put}, h('span', {}, T(name)), gainText(z.gain)); }), y.levels.length === GEAR_LEVELS.length && h('span', {class: 'dim small'}, at ? T('yours: {0}', T(at)) : T('yours are below Casual'))); };
  box.replaceChildren(...[x.head, !x.data && !x.run && empty(T('What the team would gain or lose if a character had casual, good or great artifacts with the same sets and main stats. Good ones are what the teams of the Base wear.')), ...x.notes,
    x.data && h('div', {class: 'tries' + (x.old ? ' old' : ''), 'data-rows': true}, x.data.rows.map(row)), x.data && h('p', {class: 'dim small'}, T('Two average rolls in every substat and {0} more in the most useful ones.', GEAR_LEVELS.map(([l]) => l).join(' / ')))].filter(Boolean));
}

// ---------------------------------------------------------------------------------------------
// What to pull for

const PULLS = 6; // five-star copies to spend
/** What one copy after another does for one character, the best of each number of copies: {k, n, cons, weapon, refine}. */
function pullsOf(x) {
  const out = [], k = x.key, rare5 = k => arms[k]?.rarity === 5;
  if (character(x.key).rarity === 5) for (let n = 1; x.cons + n <= 6; n++) out.push({k, n, cons: x.cons + n});
  if (rare5(x.weapon)) for (let n = 1; x.refine + n <= 5; n++) out.push({k, n, weapon: x.weapon, refine: x.refine + n});
  for (const w of meta.weapons.filter(w => w.class === pick[x.key].class && rare5(w.key) && w.key !== x.weapon && !bestArm(w.key))) out.push({k, n: 1, weapon: w.key, refine: 1});
  return out;
}
/** Put purchases into a model. */
const bought = (m, list) => ({...m, characters: m.characters.map(x => {
  const mine1 = list.filter(p => p.k === x.key);
  if (!mine1.length) return x;
  const y = clone(x);
  for (const p of mine1) if (p.weapon) { Object.assign(y, {weapon: p.weapon, refine: p.refine}); if (p.weapon !== x.weapon) { y.params = clone(pick[p.weapon].params); delete y.arm; } } else y.cons = p.cons;
  return y;
})});
trial('pulls', 'What to pull for', {stock: () => 'weapons', draw: () => drawPulls(), work: async run => {
  const m = played(run.e.model), all = m.characters.flatMap(pullsOf), ASK = 3, alone = [], got = [];
  let list = [];
  run.all = all.length + PULLS * ASK;
  // the best of each number of copies, whether it is one purchase or several played together
  run.show = () => {
    if (!alone.length) return null;
    const rows = [...all.map((p, j) => ({n: p.n, list: [p], gain: alone[j]?.gain})), ...list.map((s, j) => ({n: s.n, list: s.list, gain: got[j]?.gain})).filter(s => s.list.length > 1)].filter(s => s.gain);
    return {rows: Array.from({length: PULLS}, (_, n) => rows.filter(s => s.n === n + 1).sort((a, b) => b.gain[0] - a.gain[0]).slice(0, ASK)).filter(v => v.length), lost: alone.filter(r => r === null).length};
  };
  await playBase(run, m);
  await playFor(run, all.map(p => bought(m, [p])), alone);
  if (run.stop) return;
  const gain = new Map(all.map((p, j) => [p, alone[j]?.gain[0]]));
  // every character takes at most one step up of each kind; the sum of separate gains tells which sets are worth playing together
  const kinds = m.characters.flatMap(({key}) => [p => p.k === key && !p.weapon, p => p.k === key && p.weapon]).map(f => all.filter(p => f(p) && gain.get(p) > 0));
  let sets = [{n: 0, list: [], hope: 0}];
  for (const kind of kinds) {
    const next = sets.flatMap(s => [s, ...kind.filter(p => s.n + p.n <= PULLS).map(p => ({n: s.n + p.n, list: [...s.list, p], hope: s.hope + Math.log1p(gain.get(p))}))]);
    sets = Array.from({length: PULLS + 1}, (_, n) => next.filter(s => s.n === n).sort((a, b) => b.hope - a.hope).slice(0, 12)).flat();
  }
  list = Array.from({length: PULLS}, (_, n) => sets.filter(s => s.n === n + 1).slice(0, ASK)).flat();
  run.all = all.length + list.length;
  await playFor(run, list.map(s => bought(m, s.list)), got);
}});
let openPulls = 0;
function drawPulls() {
  const box = $('ed-pulls');
  if (!box) return;
  box.hidden = !asksNow() || !ed.model.characters.length;
  if (box.hidden) return;
  const x = askHead('pulls', T('What to pull for')), e = ed, top = Math.max(.001, ...(x.data?.rows || []).map(v => v[0].gain[0]));
  const what = p => { const y = e.model.characters.find(x => x.key === p.k); return y && h('span', {class: 'pull'}, face(y.key, 'round'), p.weapon ? [h('span', {class: 'cut'}, weapon(p.weapon).name), h('span', {class: 'dim num'}, `R${p.refine}`)] : h('b', {}, T('C{0}', p.cons))); };
  const take = s => { if (ed === e) change(m => { const next = bought(m, s.list); m.characters.forEach((y, i) => { if (next.characters[i] !== y) m.characters[i] = next.characters[i]; }); }); };
  const line = (s, n, more) => h('div', {class: 'pull-row' + (more ? ' runner' : '')}, h('span', {class: 'num dim'}, more ? '' : '×' + n), h('span', {class: 'row'}, s.list.map(what)), gainText(s.gain), tool('check', T('Try it in this team'), () => take(s), {disabled: x.old}), !more && h('i', {class: 'bar', style: `width:${Math.max(0, s.gain[0] / top) * 100}%`}));
  box.replaceChildren(...[x.head, !x.data && !x.run && empty(T('The best use of one to six five-star copies: constellations, weapons you do not have and their refinements. The best sets are played together.')), ...x.notes,
    x.data && (x.data.rows.length ? h('div', {class: 'pulls' + (x.old ? ' old' : ''), 'data-rows': true}, x.data.rows.flatMap(v => [line(v[0], v[0].n), ...openPulls ? v.slice(1).map(s => line(s, s.n, true)) : []])) : x.full && empty(T('Nothing here gives a noticeable gain.'))),
    x.data?.rows.some(v => v.length > 1) && h('button', {type: 'button', class: 'quiet', onclick: () => { openPulls = !openPulls; drawPulls(); }}, openPulls ? T('Only the best') : T('Show the runners-up')),
    x.data?.lost > 0 && h('p', {class: 'dim small'}, T('Not counted, the simulator lacks them: {0}', x.data.lost))].filter(Boolean));
}

// ---------------------------------------------------------------------------------------------
// Who else could play

// by team: who is not replaced, by default the one who leads, and whether only owned characters come
const mateChoices = new WeakMap();
let onlyMates = false; // the last choice
const matesOfTeam = e => mateChoices.get(e) || mateChoices.set(e, (c => ({stay: new Set(c?.stay || [e.model.characters[0]?.key]), only: c?.only ?? onlyMates}))(askedNow(e.id, 'mates')?.choice || answersOf(e.id).mates?.choice)).get(e);
/** The team with other characters: `list` is [[who leaves, the build of who comes]]. The newcomer takes over the turns;
    with `soft` they are read as `softened`. */
function withMates(m, list, soft) {
  const next = clone(m);
  for (const [out, x] of list) { next.characters[next.characters.findIndex(y => y.key === out)] = joinUpgrades(clone(x), m); handOverAll(next, out, x.key); }
  if (soft) { const come = list.map(([, x]) => x.key); for (const r of [next, ...next.rotations || []]) if (r.rounds) r.rounds = softened(r.rounds, come); }
  return next;
}
/** A second reading of borrowed turns, so that the fight does not stand waiting: every burst, and each skill of a newcomer after
    the first of the turn, is used only if ready. It does not always give more than the turns as written. */
function softened(rounds, come) {
  const m = {rounds};
  rewrite(m, e => {
    let used = false;
    return {...e, acts: e.acts.flatMap(a => {
      const x = partsOf(a);
      if (!x || x.soft) return [a];
      if (x.w === 'burst') return [joinParts({...x, soft: true})];
      if (x.w !== 'skill' || !come.includes(e.who)) return [a];
      const sure = used ? 0 : 1;
      used = true;
      return [sure > 0 && joinParts({...x, n: sure}), x.n > sure && joinParts({...x, soft: true, n: x.n - sure})].filter(Boolean);
    })};
  });
  return m.rounds;
}
const matesKey = e => { const {stay, only} = matesOfTeam(e); return [only, ...e.model.characters.map(x => x.key).filter(k => stay.has(k))].join(); };
/** An owned Traveler can take any element, whichever one the inventory names. */
const ownedMate = k => mineCharacter(k) || wearer(teamKey(k)) === 'traveler' && mine.characters.some(x => wearer(x.key) === 'traveler');
trial('mates', 'Who else could play', {key: e => flat(played(e.model)) + e.lag + matesKey(e), stock: e => matesOfTeam(e).only && 'characters', choice: e => ({stay: [...matesOfTeam(e).stay], only: matesOfTeam(e).only}), stale: 'The team or the choice has changed since: these numbers are for the earlier one.', draw: () => drawMates(), work: async run => {
  const {stay, only} = run.choice, m = clone(run.e.model), here = new Set(m.characters.map(x => teamKey(x.key))), out = m.characters.map(x => x.key).filter(k => !stay.includes(k));
  if (!out.length) throw new Error(T('Leave at least one character to replace.'));
  const come = meta.characters.map(x => x.key).filter(k => !here.has(teamKey(k)) && (!only || ownedMate(k)));
  if (!come.length) throw new Error(T('There is nobody to try.'));
  const gear = new Map(await Promise.all(come.map(async k => [k, await gearFor(k)]))), PAIRS = 12;
  // each replacement is played with the turns as written and as `softened`, and the better counts
  const make = list => ({list, models: [false, true].map(soft => played(withMates(m, list, soft)))}), able = list => !trouble(withMates(m, list));
  const singles = out.flatMap(o => come.map(k => [[o, gear.get(k)]])).filter(able).map(make), one = [], two = [];
  let pairs = [];
  run.all = 2 * (singles.length + (out.length > 1 ? PAIRS : 0));
  const all = () => [[singles, one], [pairs, two]].flatMap(([v, got]) => v.map((s, i) => ({s, two: [got[2 * i], got[2 * i + 1]]}))).filter(x => x.two.every(r => r !== undefined));
  const rows = () => all().flatMap(({s, two}) => { const soft = (two[1]?.gain[0] ?? -Infinity) > (two[0]?.gain[0] ?? -Infinity), best = two[+soft]; return best ? [{list: s.list, soft, gain: best.gain}] : []; }).sort((a, b) => b.gain[0] - a.gain[0]);
  // without a number for either reading: some did not finish in time, the rest the simulator cannot play
  const count = () => {
    const none = all().filter(x => !x.two[0] && !x.two[1]), slow = none.filter(({s}) => s.models.some(x => run.got[hash(flat(x))] === 0)).length;
    return {slow, lost: none.length - slow};
  };
  run.show = () => one.length > 1 ? {rows: rows(), model: m, ...count()} : null;
  await playBase(run, played(m));
  await playFor(run, singles.flatMap(s => s.models), one);
  if (run.stop) return;
  // pairs of the replacements that did best alone
  const best = rows().slice(0, 24);
  pairs = best.flatMap((a, i) => best.slice(i + 1).filter(b => a.list[0][0] !== b.list[0][0] && teamKey(a.list[0][1].key) !== teamKey(b.list[0][1].key)).map(b => ({hope: a.gain[0] + b.gain[0], list: [...a.list, ...b.list]})))
    .sort((a, b) => b.hope - a.hope).slice(0, PAIRS).map(p => p.list).filter(able).map(make);
  run.all = 2 * (singles.length + pairs.length);
  await playFor(run, pairs.flatMap(s => s.models), two);
}});
let allMates = false;
function drawMates() {
  const box = $('ed-mates');
  if (!box) return;
  const e = ed, m = e.model;
  box.hidden = !asksNow() || m.characters.length < 2;
  if (box.hidden) return;
  const x = askHead('mates', T('Who else could play')), rows = x.data?.rows || [], shown = allMates ? rows : rows.slice(0, 8), choice = matesOfTeam(e), locked = choice.stay;
  const who = h('div', {class: 'row'}, h('span', {class: 'dim small'}, T('Stay:')), m.characters.map(y => h('button', {type: 'button', class: 'press', 'aria-pressed': String(locked.has(y.key)), disabled: !!x.run, onclick: () => { if (!locked.delete(y.key)) locked.add(y.key); drawMates(); }}, face(y.key, 'round'), character(y.key).name)),
    mine.characters.length > 0 && h('label', {class: 'check'}, h('input', {type: 'checkbox', checked: choice.only, disabled: !!x.run, onchange: v => { onlyMates = choice.only = v.target.checked; drawMates(); }}), T('Only mine')));
  const keep = s => guard(async () => { const name = `${nameOf(e)}: ${s.list.map(([, y]) => character(y.key).name).join(', ')}`; await keepNow(e); await keepTeam({model: pack(withMates(x.data.model, s.list, s.soft)), lag: e.lag}, name); })();
  const line = s => h('div', {class: 'pull-row mate-row'}, h('span', {class: 'row'}, s.list.map(([o, y]) => h('span', {class: 'pull'}, h('a', {href: deskLink(e.id, o), 'aria-label': character(o).name, title: character(o).name}, face(o, 'round')), icon('next'), h('a', {class: 'pull', href: characterHref(y.key)}, face(y.key, 'round'), h('b', {class: 'cut'}, character(y.key).name))))), gainText(s.gain), act('plus', T('As a new team'), () => keep(s), 'quiet'));
  box.replaceChildren(...[x.head, who, !x.data && !x.run && empty(T('Every character the simulator knows takes the place and the turns of a teammate, with their best build from the Base; the best are also tried in pairs.')), ...x.notes,
    x.data && (rows.length ? h('div', {class: 'pulls' + (x.old ? ' old' : ''), 'data-rows': true}, shown.map(line)) : x.full && empty(T('Nobody could play these turns.'))),
    rows.length > 8 && h('button', {type: 'button', class: 'quiet', onclick: () => { allMates = !allMates; drawMates(); }}, allMates ? T('Only the best') : T(x.data.cut ? 'Show the best {0}' : 'Show all: {0}', rows.length)),
    x.data && h('p', {class: 'dim small'}, T('The turns are borrowed, so these numbers are a lower bound: a rotation found for the new team can be much better.'), x.data.slow > 0 && ' ' + T('Did not finish in time: {0}.', x.data.slow), x.data.slow !== undefined && x.data.lost > 0 && ' ' + T('Cannot be played: {0}.', x.data.lost))].filter(Boolean));
}
