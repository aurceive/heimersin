'use strict';
// Undo of an open team. The team has one buffer of steps and every rotation has its own: Undo takes back the latest step of the
// team or of the rotation on the screen, and never one of another rotation. Choosing, adding, naming, saving and deleting a
// rotation are no steps (docs/decisions.md). Loaded before edit.js, whose model it changes.
//
// A step is {n, tag, team, now, rots}. `team` is everything but the rotations as text, `now` the id of the chosen rotation and
// `rots` the rotations it touched by id; each is a pair [before, after], and a rotation that was not there is null.

const idNow = m => m.rotations[chosenOf(m)].id;
const textOf = (m, r) => r.rounds || m.rounds;
const sameText = (a, b) => a.every((c, i) => tidy(c) === tidy(b[i]));
/** The whole model in the parts a step is made of. */
function photoOf(m) {
  const {rounds, rotations, ...team} = m;
  return {team: JSON.stringify(team), now: idNow(m), rots: new Map(rotations.map((r, at) => [r.id, {at, name: r.name, rounds: [...textOf(m, r)], saved: [...r.saved]}]))};
}
/** The step from one photo to another, or nothing. With `only`, just the texts of the rotations that are in both. */
function stepOf(a, b, only) {
  const rots = {}, equal = (x, y) => x.join('\n') === y.join('\n');
  for (const id of new Set([...a.rots.keys(), ...b.rots.keys()])) {
    const x = a.rots.get(id) || null, y = b.rots.get(id) || null;
    if (x && y ? !equal(x.rounds, y.rounds) || !only && !equal(x.saved, y.saved) : !only) rots[id] = [x, y];
  }
  const team = only || a.team === b.team ? null : [a.team, b.team];
  return team || Object.keys(rots).length ? {team, now: only ? [b.now, b.now] : [a.now, b.now], rots} : null;
}
const reaches = (id, step) => !!step.team || id in step.rots;
const canTravel = (e, list) => list.some(x => reaches(idNow(e.model), x));

/** Write down what has changed since the photo `was`. Steps with the same `tag` in a row become one. */
function record(e, was, tag = null, only = false) {
  const step = stepOf(was, photoOf(e.model), only), last = e.past.at(-1);
  if (!step) return null;
  // what was taken back can no longer be repeated, unless it belongs to a rotation that is not touched
  e.next = e.next.filter(x => !reaches(idNow(e.model), x) && !Object.keys(step.rots).some(id => id in x.rots));
  if (tag && e.tag === tag && last) {
    if (step.team) last.team = [last.team?.[0] ?? step.team[0], step.team[1]];
    for (const id in step.rots) last.rots[id] = [last.rots[id] ? last.rots[id][0] : step.rots[id][0], step.rots[id][1]];
    return last;
  }
  Object.assign(step, {n: ++e.steps, tag});
  e.past.push(step);
  e.jumps = e.jumps.filter(j => !j.at || e.past.some(x => x.n === j.at));
  e.tag = tag;
  return step;
}

/** The model on the other side of a step: `to` is 0 for before it and 1 for after. Another rotation that was edited since keeps its
    text, and only its turns go to whoever is on the team now. Answers with those rotations and who takes over from whom. */
function walk(m, step, to) {
  const from = 1 - to, here = idNow(m), pairs = [], kept = new Set(), carry = v => { const x = {rounds: [...v]}; for (const p of pairs) handOver(x, ...p); return x.rounds; };
  if (step.team) {
    const [old, next] = [from, to].map(i => JSON.parse(step.team[i])), keys = x => x.characters.map(y => y.key), gone = keys(old).filter(k => !keys(next).includes(k)), come = keys(next).filter(k => !keys(old).includes(k));
    gone.forEach((k, i) => { if (come[i]) pairs.push([k, come[i]]); });
    for (const k in m) if (k !== 'rounds' && k !== 'rotations') delete m[k];
    Object.assign(m, next);
  }
  const put = (r, rounds) => { if (r.rounds) r.rounds = rounds; else m.rounds = rounds; };
  for (const r of m.rotations) {
    const [was, want] = step.rots[r.id] ? [step.rots[r.id][from], step.rots[r.id][to]] : [];
    if (want && was) {
      // another team in the place of this one brings names of its own
      if (want.name && was.name !== want.name && r.name === was.name) r.name = want.name;
      if (r.id === here || sameText(textOf(m, r), was.rounds)) put(r, [...want.rounds]); else { put(r, carry(textOf(m, r))); kept.add(r.id); }
      if (!sameText(was.saved, want.saved)) r.saved = sameText(r.saved, was.saved) ? [...want.saved] : carry(r.saved);
    } else if (!was && pairs.length) { put(r, carry(textOf(m, r))); r.saved = carry(r.saved); kept.add(r.id); }
  }
  const find = id => m.rotations.findIndex(r => r.id === id), sides = Object.entries(step.rots);
  for (const [id, v] of sides.filter(([id, v]) => v[to] && find(id) < 0).sort(([, a], [, b]) => a[to].at - b[to].at)) { const {at, name, rounds, saved} = v[to]; m.rotations.splice(at, 0, {id, name, rounds: [...rounds], saved: [...saved]}); }
  if (step.now[0] !== step.now[1] && find(step.now[to]) >= 0) chooseRotation(m, find(step.now[to]));
  for (const [id, v] of sides) if (!v[to] && find(id) >= 0 && m.rotations.length > 1 && sameText(textOf(m, m.rotations[find(id)]), v[from].rounds)) removeRotation(m, find(id));
  return {kept, carry};
}
function travel(from, to, side) {
  const e = ed, i = e[from].findLastIndex(x => reaches(idNow(e.model), x)), apart = setApart();
  // equal rounds that were only set apart are no step, but Undo puts them together again
  splits.clear();
  if (apart && from === 'past') return drawEditor();
  if (i < 0) return;
  const [step] = e[from].splice(i, 1), {kept, carry} = walk(e.model, step, side);
  // the later steps of a rotation that keeps its text have to fit the team too
  for (const x of [...e.past, ...e.next]) if (x.n > step.n) for (const id of kept) if (x.rots[id]) x.rots[id] = x.rots[id].map(v => v && {...v, rounds: carry(v.rounds), saved: carry(v.saved)});
  e[to].push(step);
  e.tag = null;
  touched(true);
}
const undo = () => travel('past', 'next', 0), redo = () => travel('next', 'past', 1);
/** For the Undo of a message: only while nothing was changed after that step. */
const takeBack = (e, step) => { if (ed === e && step && e.past.at(-1) === step) undo(); };
/** Every change that Undo would take back and every one of the inventory, from the latest: {n, m, gear}. `m` is the version before
    it, `gear` tells whether it touched more than the rotation. */
function* earlier(e) {
  const m = clone(e.model);
  for (let i = e.past.length; i >= 0; i--) {
    for (const j of e.jumps.filter(j => j.at === (e.past[i - 1]?.n ?? 0)).reverse()) yield {n: j.n, m: {...m, characters: j.characters}, gear: true};
    if (!i || !reaches(idNow(m), e.past[i - 1])) continue;
    const {n, team} = e.past[i - 1];
    walk(m, e.past[i - 1], 0);
    yield {n, m: clone(m), gear: !!team};
  }
}
