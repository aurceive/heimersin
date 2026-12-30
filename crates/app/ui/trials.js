'use strict';
// What if: how often each character should burst, the damage with artifacts of other levels, what to pull for, and who else
// could play in the team. After the burst scenarios, the artifact benchmarks, the investment comparison and the generated
// combinations of Stellar Optimizer (docs/interface.md). Every number is played in the same 300 fights.
// Loaded before base.js and uses its pieces when called.

const tried = new WeakMap(); // by team: {bursts, levels}
let trying = null; // {e, kind, done, all}

/** What an answer depends on: the team and, for some questions, what was chosen beside the button. */
const trialKey = (e, kind) => flat(played(e.model)) + e.lag + (kind === 'mates' ? matesKey(e) : '');
/** Run one question at a time for the open team; `work(run, going, step)` gives the answer that is kept with the team's key. */
async function tryOut(kind, work) {
  const e = ed, key = trialKey(e, kind), run = trying = {e, kind, done: 0, all: 0}, going = () => trying === run, draw = drawTrials;
  try {
    draw();
    const got = await work(run, going, () => { run.done++; draw(); });
    if (going()) tried.set(e, {...tried.get(e), [kind]: {key, ...got}});
  } finally {
    if (going()) trying = null;
    draw();
  }
}
const drawTrials = () => { drawBursts(); drawLevels(); drawPulls(); drawMates(); };
/** The heading of such a section, with its button, and the answer if there is one: {head, r, old, run}. */
function trialHead(kind, title, ask) {
  const e = ed, r = tried.get(e)?.[kind], run = trying?.e === e && trying.kind === kind && trying, old = !!r && r.key !== trialKey(e, kind), can = !trouble(e.model) && !e.error;
  return {r, old, run, head: h('div', {class: 'row spread'}, h('h2', {}, title), h('div', {class: 'row'}, run
    ? [h('span', {class: 'dim num', 'aria-live': 'polite'}, run.all ? T('{0} of {1}', run.done, run.all) : ''), h('button', {type: 'button', onclick: () => { trying = null; drawTrials(); }}, T('Stop'))]
    : (!r || old) && h('button', {id: `ed-${kind}-go`, type: 'button', disabled: !can || !!trying, onclick: guard(ask)}, icon('sort'), r ? T('Calculate again') : T('Calculate'))))};
}
const staleNote = x => x.old && !x.run && h('p', {class: 'warn small'}, T('The team has changed since: these numbers are for the earlier version.'));
/** A gain against now: coloured only when it is larger than its error. */
const gainText = g => g ? h('b', {class: 'num ' + (Math.abs(g[0]) < .0005 ? 'dim' : g[0] > g[1] ? 'good' : g[0] < -g[1] ? 'bad' : 'dim'), title: `± ${pct(g[1])}`}, (g[0] > 0 ? '+' : '') + pct(g[0])) : h('span', {class: 'dim', title: T('Cannot be played: not enough energy or something the simulator lacks.')}, '—');

// ---------------------------------------------------------------------------------------------
// How often to burst

const OFTEN = [[1, 'Every round'], [2, 'Every 2nd'], [3, 'Every 3rd'], [0, 'Never']];
const isBurst = a => partsOf(a)?.w === 'burst', casts = (c, k) => turns(c).some(t => t.who === k && t.acts.some(isBurst));
/** Rounds in which the character bursts when it is every `n`th, from the first one. */
const burstRounds = n => Array.from({length: 6}, (_, i) => n > 0 && i % n === 0);
/** The same rotation with the bursts of `k` only in the marked rounds. A missing one is put where another round has it. */
function burstsIn(rounds, k, marks) {
  const from = rounds.findLast(c => casts(c, k)), sample = from ? turns(from) : [], at = sample.findIndex(t => t.who === k && t.acts.some(isBurst)), nth = sample.slice(0, at).filter(t => t.who === k).length;
  return rounds.map((c, i) => {
    if (casts(c, k) === marks[i]) return c;
    const v = turns(c);
    if (marks[i]) {
      const act = sample[at].acts.find(isBurst), spot = sample[at].acts.findIndex(isBurst), turn = v.filter(t => t.who === k)[nth];
      if (turn) turn.acts.splice(spot, 0, act); else v.splice(Math.min(at, v.length), 0, {who: k, acts: [act]});
      return write(v);
    }
    for (const t of v) if (t.who === k) t.acts = t.acts.filter(a => !isBurst(a));
    // every round needs a skill or a burst of everyone
    if (!v.some(t => t.who === k && t.acts.some(a => partsOf(a)?.w === 'skill'))) v.find(t => t.who === k)?.acts.unshift('skill');
    return write(v.filter(t => t.who !== k || t.acts.length));
  });
}
const bursters = m => m.rounds.every(plain) ? m.characters.map(x => x.key).filter(k => m.rounds.some(c => casts(c, k))) : [];

const tryBursts = () => tryOut('bursts', async (run, going, step) => {
  const m = played(ed.model), lag = ed.lag, list = [];
  for (const k of bursters(ed.model)) for (const [n] of OFTEN) {
    const rounds = burstsIn(ed.model.rounds, k, burstRounds(n));
    if (rounds.join('|') !== ed.model.rounds.join('|')) list.push({k, n, rounds, model: played({...ed.model, rounds})});
  }
  run.all = list.length;
  const was = await playOne(m, lag);
  if (was.error) throw new Error(explain(was.error));
  const got = await playMany(list.map(x => x.model), lag, going, step);
  return {rows: list.map((x, i) => ({k: x.k, n: x.n, rounds: x.rounds, gain: got[i] && versus(got[i].each, was.each)}))};
});
function drawBursts() {
  const box = $('ed-bursts');
  if (!box) return;
  const who = bursters(ed.model), x = trialHead('bursts', T('How often to burst'), tryBursts), best = Math.max(0, ...(x.r?.rows || []).filter(y => y.gain && y.gain[0] > y.gain[1]).map(y => y.gain[0]));
  box.hidden = !who.length;
  const cell = (k, [n, name]) => {
    const rounds = burstsIn(ed.model.rounds, k, burstRounds(n)), now = rounds.join('|') === ed.model.rounds.join('|'), y = x.r?.rows.find(y => y.k === k && y.n === n);
    return h('button', {type: 'button', class: 'try' + (y?.gain && y.gain[0] === best && best && !x.old ? ' best' : ''), 'aria-pressed': String(now), onclick: () => { if (!now) change(m => { m.rounds = burstsIn(m.rounds, k, burstRounds(n)); }); }}, h('span', {}, T(name)), now ? h('span', {class: 'dim'}, T('now')) : x.r && gainText(y?.gain));
  };
  box.replaceChildren(...[x.head, h('p', {class: 'dim small'}, T('A press rewrites the rounds. The energy is counted, so a rarer burst also needs less energy recharge.')), staleNote(x),
    h('div', {class: 'tries' + (x.old ? ' old' : '')}, who.map(k => h('div', {class: 'try-row', style: tint(k)}, h('span', {class: 'try-who'}, face(k, 'round'), h('b', {class: 'cut'}, character(k).name)), OFTEN.map(o => cell(k, o)))))].filter(Boolean));
}

// ---------------------------------------------------------------------------------------------
// Artifacts of other levels

/** Average rolls to place freely, on top of two in every substat. The middle one is what the teams of the Base wear. */
const GEAR_LEVELS = [[10, 'Casual'], [20, 'Good'], [30, 'Great']], ROLL_STEP = 5;
/** How many free rolls one stat may hold: at 20 in all it is two for every artifact, as in the Base. */
const roomAt = (x, i, all) => Math.round(room(x, i) * Math.max(1, all / ROLLS));

const tryLevels = () => tryOut('levels', async (run, going, step) => {
  const m = played(ed.model), lag = ed.lag, base = {...m, characters: m.characters.map(x => ({...x, own: x.own || asSums(x)}))}, who = m.characters.map((x, i) => i).filter(i => m.characters[i].own);
  const wearing = (i, free) => { const y = clone(m.characters[i]); y.own = asSums({...y, free}); return {...base, characters: base.characters.map((z, n) => n === i ? y : z)}; };
  const most = GEAR_LEVELS.at(-1)[0], steps = most / ROLL_STEP, picks = STEP_STATS.map(s => meta.subs.indexOf(s)), rolls = who.map(() => Array(meta.subs.length).fill(0)), kept = who.map(() => ({0: Array(meta.subs.length).fill(0)})), useful = who.map(() => picks);
  run.all = who.length * (steps * picks.length + GEAR_LEVELS.length) + 1;
  const was = await playOne(base, lag);
  step();
  if (was.error) throw new Error(explain(was.error));
  const mean = r => r ? r.each.reduce((a, b) => a + b, 0) : -1;
  // five rolls at a time go where they add the most
  for (let n = 1; n <= steps && going(); n++) {
    const list = who.flatMap((i, w) => useful[w].filter(s => rolls[w][s] < roomAt(m.characters[i], s, n * ROLL_STEP)).map(s => { const free = [...rolls[w]]; free[s] += Math.max(0, Math.min(ROLL_STEP, roomAt(m.characters[i], s, n * ROLL_STEP) - free[s])); return {i, w, s, free}; }));
    run.all = run.done + list.length + (steps - n) * useful.reduce((a, v) => a + v.length, 0) + 3 * who.length * GEAR_LEVELS.length;
    const got = await playMany(list.map(x => wearing(x.i, x.free)), lag, going, step);
    if (!going()) return;
    who.forEach((_, w) => {
      const order = list.map((x, j) => ({...x, v: mean(got[j])})).filter(x => x.w === w).sort((a, b) => b.v - a.v);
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
  if (!going()) return;
  // a burst every round may need more recharge than one step gives, so each level is also played with one and two steps of it first
  const er = meta.subs.indexOf('er'), charged = (w, l, more) => { const free = [...kept[w][l - more]]; free[er] += more; return free; };
  const last = who.flatMap((i, w) => GEAR_LEVELS.flatMap(([l]) => [0, ROLL_STEP, 2 * ROLL_STEP].map(more => ({i, l, free: charged(w, l, more)})).filter(x => x.free[er] <= roomAt(m.characters[i], er, l))));
  run.all = run.done + last.length;
  const got = await playMany(last.map(x => wearing(x.i, x.free)), lag, going, step);
  return {rows: who.map(i => ({k: m.characters[i].key, levels: GEAR_LEVELS.map(([l]) => last.map((x, j) => ({...x, gain: got[j] && versus(got[j].each, was.each)})).filter(x => x.i === i && x.l === l).sort((a, b) => (b.gain?.[0] ?? -1) - (a.gain?.[0] ?? -1))[0])}))};
});
function drawLevels() {
  const box = $('ed-levels');
  if (!box) return;
  const who = ed.model.characters.filter(x => x.own);
  box.hidden = tabNow() !== '' || !who.length;
  if (box.hidden) return;
  const x = trialHead('levels', T('How good the artifacts are'), tryLevels);
  /** The highest level the worn artifacts are not worse than. */
  const reached = v => GEAR_LEVELS.findLast(([l]) => { const g = v.find(y => y.l === l)?.gain; return g && g[0] <= g[1]; })?.[1];
  const row = y => { const at = reached(y.levels); return h('div', {class: 'try-row', style: tint(y.k)}, h('a', {class: 'try-who', href: deskLink(ed.id, y.k)}, face(y.k, 'round'), h('b', {class: 'cut'}, character(y.k).name)),
    y.levels.map(z => { const name = GEAR_LEVELS.find(([l]) => l === z.l)[1], put = z.free.map((n, i) => n && `${stat(meta.subs[i])} ${n}`).filter(Boolean).join(', '); return h('span', {class: 'try' + (at === name ? ' best' : ''), title: T('Free rolls') + ': ' + put}, h('span', {}, T(name)), gainText(z.gain)); }), h('span', {class: 'dim small'}, at ? T('yours: {0}', T(at)) : T('yours are below Casual'))); };
  box.replaceChildren(...[x.head, !x.r && !x.run && empty(T('What the team would gain or lose if a character had casual, good or great artifacts with the same sets and main stats. Good ones are what the teams of the Base wear.')), staleNote(x),
    x.r && h('div', {class: 'tries' + (x.old ? ' old' : '')}, x.r.rows.map(row)), x.r && h('p', {class: 'dim small'}, T('Two average rolls in every substat and {0} more in the most useful ones.', GEAR_LEVELS.map(([l]) => l).join(' / ')))].filter(Boolean));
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
const tryPulls = () => tryOut('pulls', async (run, going, step) => {
  const m = played(ed.model), lag = ed.lag, all = m.characters.flatMap(pullsOf), ASK = 3;
  run.all = all.length + PULLS * ASK;
  const was = await playOne(m, lag);
  if (was.error) throw new Error(explain(was.error));
  const alone = await playMany(all.map(p => bought(m, [p])), lag, going, step);
  if (!going()) return;
  all.forEach((p, j) => { p.gain = alone[j] && versus(alone[j].each, was.each)[0]; });
  // every character takes at most one step up of each kind; the sum of separate gains tells which sets are worth playing together
  const kinds = m.characters.flatMap(({key}) => [p => p.k === key && !p.weapon, p => p.k === key && p.weapon]).map(f => all.filter(p => f(p) && p.gain > 0));
  let sets = [{n: 0, list: [], hope: 0}];
  for (const kind of kinds) {
    const next = sets.flatMap(s => [s, ...kind.filter(p => s.n + p.n <= PULLS).map(p => ({n: s.n + p.n, list: [...s.list, p], hope: s.hope + Math.log1p(p.gain)}))]);
    sets = Array.from({length: PULLS + 1}, (_, n) => next.filter(s => s.n === n).sort((a, b) => b.hope - a.hope).slice(0, 12)).flat();
  }
  const list = Array.from({length: PULLS}, (_, n) => sets.filter(s => s.n === n + 1).slice(0, ASK)).flat();
  run.all = all.length + list.length;
  const got = await playMany(list.map(s => bought(m, s.list)), lag, going, step), rows = list.map((s, j) => ({...s, gain: got[j] && versus(got[j].each, was.each)})).filter(s => s.gain);
  return {rows: Array.from({length: PULLS}, (_, n) => rows.filter(s => s.n === n + 1).sort((a, b) => b.gain[0] - a.gain[0])).filter(v => v.length), lost: all.filter(p => p.gain == null).length};
});
let openPulls = 0;
function drawPulls() {
  const box = $('ed-pulls');
  if (!box) return;
  box.hidden = tabNow() !== '' || !ed.model.characters.length;
  if (box.hidden) return;
  const x = trialHead('pulls', T('What to pull for'), tryPulls), e = ed, top = Math.max(.001, ...(x.r?.rows || []).map(v => v[0].gain[0]));
  const what = p => { const y = e.model.characters.find(x => x.key === p.k); return y && h('span', {class: 'pull'}, face(y.key, 'round'), p.weapon ? [h('span', {class: 'cut'}, weapon(p.weapon).name), h('span', {class: 'dim num'}, `R${p.refine}`)] : h('b', {}, T('C{0}', p.cons))); };
  const take = s => { if (ed === e) change(m => { const next = bought(m, s.list); m.characters.forEach((y, i) => { if (next.characters[i] !== y) m.characters[i] = next.characters[i]; }); }); };
  const line = (s, n, more) => h('div', {class: 'pull-row' + (more ? ' runner' : '')}, h('span', {class: 'num dim'}, more ? '' : n), h('span', {class: 'row'}, s.list.map(what)), gainText(s.gain), tool('check', T('Try it in this team'), () => take(s), {disabled: x.old}), !more && h('i', {class: 'bar', style: `width:${Math.max(0, s.gain[0] / top) * 100}%`}));
  box.replaceChildren(...[x.head, !x.r && !x.run && empty(T('The best use of one to six five-star copies: constellations, weapons you do not have and their refinements. The best sets are played together.')), staleNote(x),
    x.r && (x.r.rows.length ? h('div', {class: 'pulls' + (x.old ? ' old' : '')}, x.r.rows.flatMap(v => [line(v[0], v[0].n), ...openPulls ? v.slice(1).map(s => line(s, s.n, true)) : []])) : empty(T('Nothing here gives a noticeable gain.'))),
    x.r?.rows.some(v => v.length > 1) && h('button', {type: 'button', class: 'quiet', onclick: () => { openPulls = !openPulls; drawPulls(); }}, openPulls ? T('Only the best') : T('Show the runners-up')),
    x.r?.lost > 0 && h('p', {class: 'dim small'}, T('Not counted, the simulator lacks them: {0}', x.r.lost))].filter(Boolean));
}

// ---------------------------------------------------------------------------------------------
// Who else could play

const staying = new WeakMap(); // by team: characters who are not replaced, by default the one who leads
const stays = e => staying.get(e) || staying.set(e, new Set([e.model.characters[0]?.key])).get(e);
/** The team with other characters: `list` is [[who leaves, the build of who comes]]. The newcomer takes over the turns. */
function withMates(m, list) {
  const next = clone(m);
  for (const [out, x] of list) { next.characters[next.characters.findIndex(y => y.key === out)] = joinUpgrades(clone(x), m); handOverAll(next, out, x.key); }
  return next;
}
let onlyMates = false;
const matesKey = e => [onlyMates, ...e.model.characters.map(x => x.key).filter(k => stays(e).has(k))].join();
/** An owned Traveler can take any element, whichever one the inventory names. */
const ownedMate = k => mineCharacter(k) || wearer(teamKey(k)) === 'traveler' && mine.characters.some(x => wearer(x.key) === 'traveler');
const tryMates = () => tryOut('mates', async (run, going, step) => {
  const e = ed, m = clone(e.model), lag = e.lag, here = new Set(m.characters.map(x => teamKey(x.key))), out = m.characters.map(x => x.key).filter(k => !stays(e).has(k));
  if (!out.length) throw new Error(T('Leave at least one character to replace.'));
  const come = meta.characters.map(x => x.key).filter(k => !here.has(teamKey(k)) && (!onlyMates || ownedMate(k)));
  if (!come.length) throw new Error(T('There is nobody to try.'));
  const gear = new Map(await Promise.all(come.map(async k => [k, await gearFor(k)]))), PAIRS = 12;
  const make = list => ({list, model: withMates(m, list)}), singles = out.flatMap(o => come.map(k => make([[o, gear.get(k)]]))).filter(s => !trouble(s.model));
  run.all = singles.length + (out.length > 1 ? PAIRS : 0);
  const now = played(m), was = await playOne(now, lag);
  if (was.error) throw new Error(explain(was.error));
  const play = async some => { const got = await playMany(some.map(s => played(s.model, now)), lag, going, step); some.forEach((s, i) => { s.gain = got[i] && versus(got[i].each, was.each); }); return some.filter(s => s.gain); };
  const one = await play(singles);
  if (!going()) return;
  // pairs of the replacements that did best alone
  const best = [...one].sort((a, b) => b.gain[0] - a.gain[0]).slice(0, 24), pairs = best.flatMap((a, i) => best.slice(i + 1).filter(b => a.list[0][0] !== b.list[0][0] && teamKey(a.list[0][1].key) !== teamKey(b.list[0][1].key)).map(b => ({hope: a.gain[0] + b.gain[0], list: [...a.list, ...b.list]})))
    .sort((a, b) => b.hope - a.hope).slice(0, PAIRS).map(p => make(p.list)).filter(s => !trouble(s.model));
  run.all = singles.length + pairs.length;
  const two = await play(pairs);
  return {rows: [...one, ...two].sort((a, b) => b.gain[0] - a.gain[0]), lost: singles.length + pairs.length - one.length - two.length};
});
let allMates = false;
function drawMates() {
  const box = $('ed-mates');
  if (!box) return;
  const e = ed, m = e.model;
  box.hidden = tabNow() !== '' || m.characters.length < 2;
  if (box.hidden) return;
  const x = trialHead('mates', T('Who else could play'), tryMates), rows = x.r?.rows || [], shown = allMates ? rows : rows.slice(0, 8), locked = stays(e);
  const who = h('div', {class: 'row'}, h('span', {class: 'dim small'}, T('Stay:')), m.characters.map(y => h('button', {type: 'button', class: 'press', 'aria-pressed': String(locked.has(y.key)), disabled: !!x.run, onclick: () => { if (!locked.delete(y.key)) locked.add(y.key); drawMates(); }}, face(y.key, 'round'), character(y.key).name)),
    mine.characters.length > 0 && h('label', {class: 'check'}, h('input', {type: 'checkbox', checked: onlyMates, disabled: !!x.run, onchange: v => { onlyMates = v.target.checked; drawMates(); }}), T('Only mine')));
  const keep = s => guard(async () => { const name = `${nameOf(e)}: ${s.list.map(([, y]) => character(y.key).name).join(', ')}`; await keepNow(e); await keepTeam({model: pack(s.model), lag: e.lag}, name); })();
  const line = s => h('div', {class: 'pull-row mate-row'}, h('span', {class: 'row'}, s.list.map(([o, y]) => h('span', {class: 'pull'}, face(o, 'round'), icon('next'), face(y.key, 'round'), h('b', {class: 'cut'}, character(y.key).name)))), gainText(s.gain), act('plus', T('As a new team'), () => keep(s), 'quiet'));
  box.replaceChildren(...[x.head, who, !x.r && !x.run && empty(T('Every character the simulator knows takes the place and the turns of a teammate, with their best build from the Base; the best are also tried in pairs.')), x.old && !x.run && h('p', {class: 'warn small'}, T('The team or the choice has changed since: these numbers are for the earlier one.')),
    x.r && (rows.length ? h('div', {class: 'pulls' + (x.old ? ' old' : '')}, shown.map(line)) : empty(T('Nobody could play these turns.'))),
    rows.length > 8 && h('button', {type: 'button', class: 'quiet', onclick: () => { allMates = !allMates; drawMates(); }}, allMates ? T('Only the best') : T('Show all: {0}', rows.length)),
    x.r && h('p', {class: 'dim small'}, T('The turns are borrowed, so these numbers are a lower bound: a rotation found for the new team can be much better.'), x.r.lost > 0 && ' ' + T('Could not play: {0}.', x.r.lost))].filter(Boolean));
}
