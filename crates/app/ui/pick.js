'use strict';
// Picking artifacts, and weapons if asked, for a team out of the user's own inventory. The rotation and levels stay; the
// module finds the best five for one character (pronoia, search/pick.rs), and this file goes over the characters and their possible sets.
// It runs in this browser on workers. Loaded before base.js and uses its pieces when called.

const SLOTS5 = Object.keys(SLOT);
// the last choices; `out` are the artifacts turned down, by what they are: their numbers change with the inventory
const picking = {sets: 'any', others: false, who: null, level: 0, out: new Set(), arms: false, limit: 3, mains: {}};
/** Main stats allowed for a character: {sands, goblet, circlet}, sets of GOOD names; an empty one allows all. */
const mainsOf = k => picking.mains[k] ||= {sands: new Set(), goblet: new Set(), circlet: new Set()};
/** Put an owned weapon into a character of a model. */
const armWith = (x, w) => { const key = low(w.key); Object.assign(x, {weapon: key, refine: w.refinement, params: clone(pick[key].params)}); setLevel(x, 'arm', levelOf(w)); return x; };
const turnedDown = (out = picking.out) => new Set(mine.artifacts.map((x, i) => i).filter(i => out.has(pieceKey(mine.artifacts[i]))));

/** What sets a character could wear: [[{key, count}], …]. Two pieces are needed in different slots. */
function setChoices(items) {
  const slots = {};
  for (const x of items) (slots[x.set] ||= new Set()).add(x.slot);
  const known = meta.sets.map(s => s.key).filter(k => slots[k]), two = known.filter(k => slots[k].size > 1), out = known.filter(k => slots[k].size > 3).map(key => [{key, count: 4}]);
  two.forEach((a, i) => { for (const b of two.slice(i + 1)) if (new Set([...slots[a], ...slots[b]]).size > 3) out.push([{key: a, count: 2}, {key: b, count: 2}]); });
  return out.length ? out : [[]];
}

/** Sums are added up in any order, so neither the order of the stats nor the last digit matters. */
const sameSums = (a, b) => [...new Set([...Object.keys(a), ...Object.keys(b)])].every(k => Math.abs((a[k] || 0) - (b[k] || 0)) < 1e-3);
/** Pick for the characters `who` of the packed model `m`. `say(who)` tells whose artifacts are looked at. Every better team goes to
    `run.found(got)` at once, so the pick can be stopped at any moment by `run.stop`. What is found: the damage in the fights of
    the pick, the new model and the chosen artifacts, numbers in `mine.artifacts` by character. `out` holds the numbers that must not be used,
    `level` is the lowest level that will do, `mains` are the main stats allowed; with `arms` weapons are chosen too, their numbers in `mine.weapons` come as `guns`. */
async function pickAll({m, lag, who, any: allSets, others, out, level = 0, mains = {}, arms: withArms, shares}, run, say) {
  pool ||= makePool();
  // the inventory may be changed while the pick goes: the numbers are those of the one it began with
  const {artifacts: all, weapons} = mine, mainFits = (k, x) => !mains[k]?.[x.slotKey]?.size || mains[k][x.slotKey].has(x.mainStatKey);
  const stats = all.map(x => sumOf([x])), team = new Set(m.characters.map(x => wearer(teamKey(x.key))));
  const home = i => wearer(all[i].location), usable = all.map((x, i) => i).filter(i => SLOTS5.includes(all[i].slotKey) && !out?.has(i) && all[i].level >= level && (others || !all[i].location || team.has(home(i))));
  // the pieces of the team as it is, whether they are worn in the inventory or only picked for this team
  const worn = k => {
    const f = Array(5).fill(null), list = piecesOf(m.characters.find(x => x.key === k))?.list;
    usable.forEach(i => { if ((list ? list.includes(all[i]) : all[i].location && home(i) === wearer(teamKey(k))) && (!who.includes(k) || mainFits(k, all[i]))) f[SLOTS5.indexOf(all[i].slotKey)] = i; });
    return f;
  };
  // whoever is not being fitted but wears real artifacts keeps them
  const kept = new Set(m.characters.filter(x => x.own && !who.includes(x.key)).flatMap(x => worn(x.key)).filter(i => i !== null));
  const now = {...m, characters: m.characters.map(clone)}, tops = {};
  let top = 0, any = false;
  /** A whole team is put together: is it the best so far? */
  const seen = s => { if (!run.stop && order.every(k => s.took[k]) && s.dps > top) { top = s.dps; run.found({dps: s.dps, model: {...m, characters: s.characters.map(clone)}, took: {...s.took}, guns: {...s.guns}}); } };
  const order = [...who].sort((a, b) => (shares?.[b] || 0) - (shares?.[a] || 0));
  /** Fit `k` of the team `team` to `sets` out of `items`. */
  const one = async (k, sets, items, start, most, team = now.characters) => {
    const model = {...now, characters: team.map(x => x.key === k ? {...x, sets} : x)}, real = f => f.map(i => i === null ? null : items[i]);
    const r = await engineAsk({pick: {model, lag, who: k, items: items.map(i => ({slot: SLOTS5.indexOf(all[i].slotKey), set: low(all[i].setKey), stats: stats[i]})), start, most}}, 120);
    return r && {sets, dps: r.dps, was: r.was, five: real(r.five), other: r.other.map(real)};
  };
  /** Do the jobs on all workers, best answer first. With `enough` the rest are left out after the first such answer. */
  const each = async (jobs, f, enough) => {
    const left = [...jobs], out = [];
    let failed;
    await Promise.all(Array.from({length: Math.min(pool.n, jobs.length)}, async () => {
      while (left.length && !run.stop && !failed) {
        try { const r = await f(left.shift()); if (r) out.push(r); if (r && enough?.(r)) left.length = 0; } catch (e) { failed = e; }
      }
    }));
    if (failed && !run.stop) throw failed;
    return out.sort((a, b) => b.dps - a.dps);
  };
  const free = (k, took) => { const busy = new Set([...kept, ...Object.entries(took).filter(([c]) => c !== k).flatMap(([, f]) => f)]); return usable.filter(i => !busy.has(i) && mainFits(k, all[i])); };
  /** Owned weapons this character could take, one of every kind; a copy that a teammate holds is not free. */
  const armsFor = (k, guns) => {
    const x = now.characters.find(y => y.key === k), seen = new Set(), mates = now.characters.filter(y => y.key !== k);
    return weapons.map((w, i) => i).filter(i => {
      const w = weapons[i], key = low(w.key), id = [key, w.refinement, ...levelOf(w)].join();
      if (pick[key]?.class !== pick[x.key].class || !others && w.location && !team.has(wearer(w.location)) || Object.entries(guns).some(([c, j]) => c !== k && j === i)) return false;
      // teammates who keep their weapon may hold this very copy
      const holds = mates.filter(y => guns[y.key] == null && y.weapon === key).length, spare = weapons.filter((z, j) => low(z.key) === key && !Object.values(guns).includes(j)).length;
      if (holds >= spare || x.weapon === key && x.refine === w.refinement && (x.arm || [90, 90]) + '' === levelOf(w) + '' || seen.has(id)) return false;
      return seen.add(id);
    });
  };
  /** Try other weapons on what the character wears now, then fit artifacts to the two best: {gun, r}, or nothing better. */
  const rearm = async (k, took, guns, best) => {
    const at = now.characters.findIndex(x => x.key === k), was = now.characters[at], items = free(k, took), sets = was.sets, start = local(took[k], items), dressed = i => armWith(clone(was), weapons[i]);
    const rough = await each(armsFor(k, guns), async i => { const [r] = await engineAsk({eval: {items: [{...now, characters: now.characters.map((x, n) => n === at ? dressed(i) : x)}], lag, rolls: 24, detail: false}}, 120); return r && !r.error && 2 * r.whole >= 24 && {gun: i, dps: r.mean}; });
    let top;
    for (const {gun} of rough.slice(0, 2)) {
      if (run.stop) break;
      now.characters[at] = dressed(gun);
      const r = (await each([sets], s => one(k, s, items, start, 24)))[0];
      if (r && r.dps > (top?.r.dps ?? best * 1.0002)) top = {gun, r};
    }
    now.characters[at] = top ? dressed(top.gun) : was;
    return top;
  };
  const local = (five, items) => { const f = five.map(i => i === null ? null : items.indexOf(i)); return f.includes(-1) ? null : f; };
  const setsOf = k => now.characters.find(x => x.key === k).sets, same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  /** The best build of one character; `took` is what everyone has chosen, `start` the build to improve. */
  const fit = async (k, took, start) => {
    const items = free(k, took), was = setsOf(k), from = s => start && same(s, was) ? local(start, items) : null;
    say(k);
    if (tops[k]) return (await each([was, ...tops[k].filter(s => !same(s, was))], s => one(k, s, items, from(s), 12)))[0];
    const list = items.map(i => ({slot: all[i].slotKey, set: low(all[i].setKey)})), choices = any ? setChoices(list) : [was];
    const rough = await each(choices.some(s => same(s, was)) || !from(was) ? choices : [was, ...choices], s => one(k, s, items, from(s), any ? 3 : 24));
    if (any && rough.length) tops[k] = rough.slice(0, 6).map(r => r.sets);
    return any && rough.length ? (await each(rough.slice(0, 3), r => one(k, r.sets, items, local(r.five, items), 24)))[0] : rough[0];
  };
  const dress = (x, r) => Object.assign(x, {sets: r.sets, own: sumOf(r.five.filter(i => i !== null).map(i => all[i]))});
  /** Go over the characters until nothing improves. */
  const climb = async (took, rounds, best = 0, guns = {}) => {
    const others = {}, put = (k, r) => { took[k] = r.five; dress(now.characters.find(x => x.key === k), r); best = r.dps; seen({dps: best, took, guns, characters: now.characters}); };
    for (let round = 0, better = true; better && round < rounds; round++) {
      better = false;
      for (const k of order) {
        const r = await fit(k, took, took[k]);
        if (run.stop) return null;
        if (!r && !took[k]) throw new Error(any ? T('No artifacts in the inventory let {0} play this rotation.', character(k).name) : T('The inventory has no pieces of these sets for {0} that let the rotation play.', character(k).name));
        // the first answer tells what the team gives as it is
        if (r?.was) best ||= r.was;
        if (r) others[k] = {sets: r.sets, fives: r.other};
        if (r && (!took[k] || r.dps > (best || r.was || 0) * 1.0002)) { put(k, r); better = true; }
        const other = withArms && await rearm(k, took, guns, best);
        if (run.stop) return null;
        if (other) { guns[k] = other.gun; put(k, other.r); better = true; }
      }
      if (who.length < 2 && !withArms) break;
    }
    return {dps: best, took, guns, others, characters: now.characters};
  };
  /** Changes of several characters at once, which going over them one by one cannot find: someone takes pieces from teammates, or
      wears another amount of energy, and the others are fitted to that. Alone each of these steps loses. */
  const together = async found => {
    const refit = async (s, k) => {
      const items = free(k, s.took), x = s.characters.find(x => x.key === k), r = await one(k, x.sets, items, s.took[k] && local(s.took[k], items), 8, s.characters);
      if (!r) return null;
      const next = {...s, dps: r.dps, took: {...s.took, [k]: r.five}, others: {...s.others, [k]: {sets: r.sets, fives: r.other}}, characters: s.characters.map(y => y === x ? dress(clone(x), r) : y)};
      return next;
    };
    const move = async ({k, five, sets}) => {
      let s = found;
      say(k);
      if (five) s = {...s, took: {...s.took, [k]: five}, characters: s.characters.map(x => x.key === k ? dress(clone(x), {sets, five}) : x)};
      else {
        // the first choice of everything that is not kept, whoever has it
        s = await refit({...s, took: {[k]: s.took[k]}}, k);
        if (!s || same(s.took[k], found.took[k])) return null;
        s.took = {...found.took, [k]: s.took[k]};
      }
      const taken = new Set(s.took[k].filter(i => i !== null)), robbed = order.filter(c => c !== k && s.took[c].some(i => taken.has(i)));
      s.took = {...s.took};
      for (const c of robbed) delete s.took[c];
      for (const c of [...robbed, ...order.filter(c => c !== k && !robbed.includes(c)), k]) {
        if (run.stop) return null;
        s = await refit(s, c);
        // whoever is fitted next can make up for a little, not for this much
        if (!s || !robbed.slice(robbed.indexOf(c) + 1).length && s.dps < found.dps * .985) return null;
      }
      seen(s);
      return s;
    };
    const jobs = order.flatMap(k => [{k}, ...(found.others[k]?.fives || []).map(five => ({k, five, sets: found.others[k].sets}))]), better = s => s.dps > found.dps * 1.0002;
    return (await each(jobs, move, better)).find(better);
  };
  // from what is worn now, everyone else's artifacts staying where they are
  const start = Object.fromEntries(who.map(k => [k, worn(k)])), real = m.characters.filter(x => who.includes(x.key)).every(x => x.own && start[x.key].every(i => i !== null) && sameSums(x.own, sumOf(start[x.key].map(i => all[i]))));
  const [base] = real ? await engineAsk({eval: {items: [m], lag, rolls: 24, detail: false}}, 120) : [];
  if (allSets) {
    // with the sets as they are a whole team is ready in seconds, so there is something to see and to stop at
    try { await climb({}, 1); } catch { /* the inventory lacks these sets */ }
    now.characters = m.characters.map(clone);
    if (run.stop) return;
    any = true;
  }
  let found = base && !base.error && 2 * base.whole >= 24 ? await climb({...start}, 3) : null;
  if (run.stop) return;
  // and from nothing: the first to choose may take what a teammate wears
  if (who.length > 1 || !found) {
    now.characters = m.characters.map(clone);
    try { const other = await climb({}, 3); if (other && (!found || other.dps > found.dps)) found = other; } catch (e) { if (!found) throw e; }
  }
  while (who.length > 1 && !run.stop && found) found = await together(found);
}

// ---------------------------------------------------------------------------------------------
// A pick goes on without its window, which only shows it

const picks = new Set(); // those that go, wait in the line (line.js) or have an end nobody has seen
const pickOf = id => [...picks].find(r => r.e.id === id);
/** Is the window open on this pick? */
const pickSeen = r => !!($('dialog')?.open && r.box?.isConnected);
const pickKey = (m, lag) => hash(flat(m) + lag), pickStock = () => stockMark('artifacts') + stockMark('weapons');
const eachOf = (v, f) => Object.fromEntries(Object.entries(v).map(([k, x]) => [k, f(x)]));
/** What was found, with the pieces themselves beside their numbers: the numbers change with the inventory. */
const packFound = ({model, took, guns}, inv) => ({model, took: eachOf(took, f => f.map(i => i === null ? null : [i, pieceKey(inv.artifacts[i])])), guns: eachOf(guns, i => [i, armKey(inv.weapons[i])])});
/** The same by the numbers of the inventory as it is now, or nothing if a piece is gone from it. */
function unpackFound({model, took, guns}) {
  let gone = false;
  const finder = (list, name) => {
    const used = new Set();
    return x => {
      if (!x) return null;
      const [n, key] = x, fits = i => list[i] && !used.has(i) && name(list[i]) === key, i = fits(n) ? n : list.findIndex((y, j) => fits(j));
      if (i < 0) gone = true;
      used.add(i);
      return i;
    };
  };
  const piece = finder(mine.artifacts, pieceKey), arm = finder(mine.weapons, armKey), got = {model, took: eachOf(took, f => f.map(piece)), guns: eachOf(guns, arm)};
  return gone ? null : got;
}

/** Put the found builds into a model. It may have changed while the pick went: what was not chosen stays as it is. */
function putFound(m, list, guns) {
  for (const x of list) {
    const y = m.characters.find(y => y.key === x.key);
    if (!y) continue;
    Object.assign(y, {own: x.own, sets: x.sets});
    if (guns[x.key] == null) continue;
    Object.assign(y, {weapon: x.weapon, refine: x.refine, params: clone(x.params)});
    setLevel(y, 'arm', x.arm || [90, 90]);
  }
}
/** The number of the page for a version: the same 300 fights as everywhere. */
async function play300(model, lag) {
  const [x] = await engineAsk({eval: {items: [model], lag, rolls: 300, detail: false}}, 120);
  return {error: x.error, mean: x.mean, se: x.se, whole: x.whole, each: x.each?.map(round7)};
}
/** Start a pick for the team of `e` with the choices of `picking`. The window gives it `box` and `show`, `tick` and `better`, which draw it there. */
function startPick({e, m, lag, detail}) {
  const limit = picking.limit * 60, spent = () => lineTime(r.turn) / 1000, waiting = [], how = {who: [...picking.who], any: picking.sets === 'any', others: picking.others, level: picking.level, arms: picking.arms, mains: eachOf(picking.mains, v => eachOf(v, x => new Set(x)))}, out = new Set(picking.out);
  let end, checking = null;
  const halted = new Promise(ok => { end = ok; });
  const r = {e, m, lag, key: pickKey(m, lag), limit, spent, stop: false, ending: false, over: false, seen: false, quiet: false, best: null, was: null, failed: null, trying: null,
    halt: () => { r.stop = r.ending = true; end(); r.tick?.(); },
    found: got => { waiting.push(got); checking ||= check300().finally(() => { checking = null; }); }};
  r.turn = {quick: true, long: true, name: () => T('Pick my artifacts'), about: () => nameOf(e), href: () => deskLink(e.id), here: () => r.seen || pickSeen(r), press: () => { pickWanted = r; if (location.hash === deskLink(e.id)) landPick(); }, part: () => spent() / limit, left: () => Math.max(0, limit - spent())};
  // the search counts on few fights; what is shown and kept is checked on the same 300 as every number of the page
  const check300 = async () => {
    r.was ||= await play300(m, lag);
    while (waiting.length) {
      // in turn, for the best on few fights is not always the best on many; once it is over, only the last one
      const got = r.stop ? waiting.splice(0).at(-1) : waiting.shift(), now = await play300(got.model, lag);
      if (now.error || r.best && now.mean <= r.best.now.mean) continue;
      r.best = {got: packFound(got, r.inv), now};
      keepPick(r, 'running');
      if (!r.stop) r.better?.();
    }
  };
  const go = async () => {
    if (!await comes) { picks.delete(r); return r.show?.(); }
    Object.assign(r, {inv: mine, stock: pickStock()});
    const timer = setInterval(() => { if (spent() >= limit) r.halt(); r.tick?.(); }, 500);
    r.show?.();
    const work = pickAll({m, lag, ...how, out: turnedDown(out), shares: detail?.characters}, r, k => { r.trying = k; r.tick?.(); });
    // the pieces in work end a little after Stop: until then the next in line waits
    work.catch(() => {}).then(() => checking).catch(() => {}).then(() => leaveLine(r.turn, {failed: !r.best, quiet: r.quiet}));
    try { await Promise.race([work, halted]); } catch (x) { r.failed = x; }
    clearInterval(timer);
    r.halt();
    await checking?.catch(x => { r.failed ||= x; });
    r.over = true;
    if (r.best) keepPick(r, 'done');
    // a closed window: the end waits for the next time it is opened
    if (pickSeen(r)) r.show(); else if (r.quiet && !r.best) picks.delete(r);
  };
  picks.add(r);
  const comes = enterLine(r.turn);
  go();
  return r;
}
/** Keep what a pick has found for its team. One that is running when the page is closed is read back as `closed`. */
function keepPick({e, gone, key, stock, best, was}, state) {
  if (gone) return;
  answersOf(e.id).pick = {key, stock, by: engineMark(), state, time: Date.now(), data: {...best, was}};
  keepAnswers(e.id);
}
/** The team is deleted: nobody needs its pick. */
function dropPick(id) {
  const r = pickOf(id);
  if (!r) return;
  picks.delete(r);
  r.gone = r.quiet = r.seen = true;
  if (r.turn.state === 'waiting') cancelTurn(r.turn); else r.halt();
  drawLine();
}
let pickWanted = null; // the pick whose sign in the header was pressed
/** Open its window once its team is on the screen. */
function landPick() {
  const r = pickWanted;
  pickWanted = null;
  if (r && $('editor') && ed?.id === r.e.id) pickEdited();
}

/** The window: what to fit, the progress and the answer. `use(characters, guns)` puts the found builds into the team. */
let openMains = false;
function pickDialog({e, m, lag, detail, use}) {
  const keys = m.characters.map(x => x.key), chosen = new Set(picking.who?.filter(k => keys.includes(k)).length ? picking.who.filter(k => keys.includes(k)) : keys.filter(k => mineCharacter(k)).length ? keys.filter(k => mineCharacter(k)) : keys);
  const box = h('div', {class: 'stack'}), check = (id, label, on, put) => h('label', {class: 'check'}, h('input', {id, type: 'checkbox', checked: on, onchange: e => put(e.target.checked)}), label);
  const knownArms = mine.weapons.filter(w => pick[low(w.key)]).length, top = dialogHead(T('Pick my artifacts')), stock = l => mine.artifacts.filter(x => x.level >= l && !picking.out.has(pieceKey(x))).length;
  const again = () => { dialog(top, box); $('dialog').classList.add('wide-dialog'); ask(); };
  const playable = x => !x.error && 2 * x.whole >= x.each.length, plus = d => (d > 0 ? '+' : '') + pct(d);
  /** The last pick of this team, if nothing it depends on has changed. */
  const last = () => { const a = answersOf(e.id).pick; return a && a.key === pickKey(m, lag) && a.stock === pickStock() && a.by === engineMark() && a.data; };
  const ask = () => box.replaceChildren(...!mine.artifacts.length ? [empty(T('The inventory is empty. Import a GOOD file with your artifacts, and the best of them will be found for this rotation.')), h('div', {class: 'row'}, act('upload', T('Import'), importMine, 'main'))] : [
    last() && h('div', {class: 'note calm'}, h('span', {}, T('The last pick for this team found {0} DPS.', int(last().now.mean)), answersOf(e.id).pick.state === 'closed' && ' ' + T('Interrupted: the page was closed') + '.'), h('button', {id: 'pi-last', type: 'button', onclick: () => show({m, ...last()})}, T('Show'))),
    h('p', {class: 'dim'}, T('Finds the best artifacts from your inventory for this rotation. Levels and the rotation itself stay the same.')),
    h('div', {class: 'stack'}, h('b', {}, T('For whom')), h('div', {class: 'who'}, keys.map(k => h('button', {id: 'pi-' + k, type: 'button', class: 'pick-who', 'aria-pressed': String(chosen.has(k)), onclick: e => { if (!chosen.delete(k)) chosen.add(k); e.currentTarget.setAttribute('aria-pressed', String(chosen.has(k))); }}, face(k, 'round'), h('span', {class: 'cut'}, character(k).name), icon('check'))))),
    h('div', {class: 'fields two'}, picker(T('Artifact sets'), [['any', T('try all sets')], ['same', T('keep the sets of the team')]], picking.sets, v => { picking.sets = v; }), picker(T('Artifact level'), [[0, T('any')], [16, T('+16 and up')], [20, '+20']].map(([l, t]) => [l, `${t} · ${int(stock(l))}`]), picking.level, v => { picking.level = +v; }), picker(T('Time at most'), [1, 3, 10, 30].map(n => [n, many(n, 'minute', 'minutes')]), picking.limit, v => { picking.limit = +v; })),
    h('div', {class: 'row'}, h('span', {class: 'dim'}, T('Never take: {0}', many(turnedDown().size, 'artifact', 'artifacts'))), h('button', {id: 'pi-out', type: 'button', class: 'quiet', onclick: () => turnDown(again)}, T('Choose')), turnedDown().size > 0 && h('button', {type: 'button', class: 'quiet', onclick: () => { picking.out.clear(); ask(); }}, T('Allow them again'))),
    h('details', {class: 'pi-mains', open: openMains, ontoggle: e => { openMains = e.currentTarget.open; }}, h('summary', {}, T('Main stats')), empty(T('Nothing pressed allows everything.')), keys.map(k => h('div', {class: 'main-row'}, h('span', {class: 'try-who'}, face(k, 'round'), h('b', {class: 'cut'}, character(k).name)), ['sands', 'goblet', 'circlet'].map(s => { const has = MAINS[s].filter(q => mine.artifacts.some(x => x.slotKey === s && x.mainStatKey === q)); return h('span', {class: 'row tight'}, icon(s), toggles(has.map(q => [q, statIcon(GOOD_STAT[q]), `${T(SLOT[s])}: ${stat(GOOD_STAT[q])}`]), mainsOf(k)[s], () => {}, `${character(k).name}, ${T(SLOT[s])}`)); })))),
    check('pi-arms', T('Pick weapons too, from the ones you have'), picking.arms, on => { picking.arms = on; }),
    knownArms < mine.weapons.length && h('p', {class: 'dim small'}, T('The simulator knows {0} of your {1} weapons; the rest are skipped.', knownArms, mine.weapons.length)),
    check('pi-others', T('Also take what characters outside the team wear'), picking.others, on => { picking.others = on; }),
    h('div', {class: 'row'}, h('button', {id: 'pi-start', type: 'button', class: 'main', onclick: guard(start)}, icon('flower'), T('Pick')))].filter(Boolean));
  const start = () => {
    if (!chosen.size) throw new Error(T('Choose at least one character.'));
    picking.who = [...chosen];
    follow(startPick({e, m, lag, detail}));
  };
  /** Show a pick here, whatever it does now. */
  const follow = r => {
    Object.assign(r, {box, tick: null, better: null, show: () => { if (pickSeen(r)) draw(); }});
    const draw = () => (r.over ? ended : r.turn.state === 'waiting' ? waits : r.turn.state === 'cancelled' ? choices : goes)(r);
    draw();
  };
  /** The choices again, when the button that was pressed is gone. */
  const choices = () => { ask(); $('pi-start')?.focus({preventScroll: true}); };
  const waits = r => {
    box.replaceChildren(h('p', {}, inPlace(r.turn)), h('p', {class: 'dim'}, T('Now: {0}.', lineName(line.now))), h('div', {class: 'row'}, h('button', {id: 'pi-cancel', type: 'button', onclick: () => cancelTurn(r.turn)}, T('Do not start'))));
    $('pi-cancel').focus();
  };
  const goes = r => {
    const {limit} = r, team = r.m.characters.map(x => x.key);
    const bar = h('i', {style: 'width:0%'}), says = h('span', {}), time = h('span', {class: 'dim num'}), top = h('div', {'aria-live': 'polite'}), list = h('div', {class: 'stack'}), stop = h('button', {id: 'pi-stop', type: 'button', onclick: () => { r.quiet = true; r.halt(); }}, T('Stop'));
    const tiny = ([i]) => { const x = r.inv.artifacts[i]; return h('span', {class: 'row tight piece-tiny', role: 'img', 'aria-label': `${suitName(x.setKey)}, ${T(SLOT[x.slotKey])}, ${stat(GOOD_STAT[x.mainStatKey])}, +${x.level}`, title: `${suitName(x.setKey)}, ${T(SLOT[x.slotKey])}`}, h('span', {class: 'tile small-tile'}, picture('sets', `${low(x.setKey)}_${x.slotKey}`) || icon(x.slotKey)), statIcon(GOOD_STAT[x.mainStatKey]), h('b', {class: 'num'}, '+' + x.level)); };
    r.better = () => {
      const {got, now} = r.best, {was} = r, diff = playable(was) && playable(now) && versus(now.each, was.each);
      stop.textContent = T('Stop and show this');
      stop.className = 'main';
      top.replaceChildren(h('div', {class: 'versus'}, h('div', {}, h('span', {class: 'dim small'}, T('Now')), h('b', {class: 'num'}, playable(was) ? int(was.mean) : T('unplayable'))), icon('next'),
        h('div', {}, h('span', {class: 'dim small'}, T('Best so far')), h('b', {class: 'num'}, playable(now) ? int(now.mean) : T('unplayable'), h('small', {class: 'dim'}, ` ± ${int(now.se)} DPS`))), diff && h('span', {class: 'gain num ' + (diff[0] > diff[1] ? 'good' : diff[0] < -diff[1] ? 'bad' : 'dim')}, plus(diff[0]))));
      list.replaceChildren(...team.filter(k => got.took[k]).map(k => h('div', {class: 'so-far', style: tint(k, team)}, face(k, 'round'), h('span', {class: 'way-text'}, h('b', {class: 'cut'}, character(k).name), h('span', {class: 'dim small'}, setsName(got.model.characters.find(x => x.key === k)))), h('span', {class: 'row'}, got.guns[k] && h('span', {class: 'dim small'}, weapon(low(r.inv.weapons[got.guns[k][0]].key)).name), got.took[k].filter(Boolean).map(tiny)))));
    };
    r.tick = () => {
      const t = r.spent();
      bar.style.width = `${Math.min(100, t / limit * 100)}%`;
      time.textContent = T('{0}, at most {1}', clock(t), clock(limit));
      says.textContent = r.ending ? T('Checking in 300 fights…') : r.trying ? T('Trying artifacts for {0}', character(r.trying).name) : '';
      stop.disabled = r.ending;
    };
    top.append(empty(T('Putting the first full set together. It appears here in a moment and is then improved.')));
    if (r.best) r.better();
    r.tick();
    // the button stands above the list: on a phone the list is longer than the screen
    box.replaceChildren(top, h('div', {class: 'progress'}, bar), h('div', {class: 'row spread'}, says, time), h('div', {class: 'row'}, stop, h('span', {class: 'dim small'}, T('It ends by itself once nothing better is left to try. Stop at any moment: the best found stays.') + ' ' + T('This window can be closed: the pick goes on.'))), list);
    stop.focus();
  };
  const ended = r => {
    r.seen = true;
    picks.delete(r);
    drawLine();
    if (r.best) {
      const notes = [r.stock !== pickStock() && T('Your inventory has changed since: a new pick may find better.')], found = r.key !== pickKey(m, lag) && unpackFound(r.best.got);
      if (found) recount(found); else show({m: r.m, was: r.was, ...r.best, notes});
      if (r.failed) say(r.failed.message);
    }
    else if (r.failed) box.replaceChildren(h('div', {class: 'note'}, r.failed.message), h('div', {class: 'row'}, h('button', {type: 'button', onclick: ask}, T('Back'))));
    else { choices(); say(T('Stopped before the first full set was put together.')); }
  };
  /** The team has changed while the pick went: the same pieces are counted on the team as it is now. */
  const recount = async ({model, took, guns}) => {
    const next = clone(m), here = v => Object.fromEntries(Object.entries(v).filter(([k]) => keys.includes(k))), wait = empty(T('The team has changed since: counting for the team as it is now.'));
    if (!Object.keys(here(took)).length) return choices();
    putFound(next, model.characters.filter(x => took[x.key]), guns);
    box.replaceChildren(wait);
    try {
      const [was, now] = await Promise.all([play300(m, lag), play300(next, lag)]);
      if (now.error) throw new Error(explain(now.error));
      const best = {got: packFound({model: next, took: here(took), guns: here(guns)}, mine), now}, key = pickKey(m, lag), stock = pickStock();
      keepPick({e, key, stock, best, was}, 'done');
      if (wait.isConnected) show({m, was, ...best, notes: [T('The team has changed since the pick began: these numbers are for the team as it is now, and a new pick may find better.')]});
    } catch (x) { if (wait.isConnected) box.replaceChildren(h('div', {class: 'note'}, x.message), h('div', {class: 'row'}, h('button', {type: 'button', onclick: ask}, T('Back')))); }
  };
  /** The answer; `m` is the team it was found for. */
  const show = ({m, got, was, now, notes = []}) => {
    const found = unpackFound(got), keys = m.characters.map(x => x.key);
    if (!found) return box.replaceChildren(h('div', {class: 'note'}, T('Some of the artifacts or weapons it found are no longer in your inventory. Pick again.')), h('div', {class: 'row'}, h('button', {type: 'button', onclick: ask}, T('Back'))));
    const {model, took, guns} = found;
    let wear = false;
    const plays = playable, diff = plays(was) && plays(now) && versus(now.each, was.each);
    // compared with what the character has in this team, which need not be what they wear in the inventory
    const before = Object.fromEntries(m.characters.map(x => [x.key, piecesOf(x)])), mineNow = (k, slot) => mine.artifacts.indexOf(before[k]?.list.find(y => y.slotKey === slot));
    const withPieces = (k, list) => { const x = clone(m.characters.find(x => x.key === k)); wearArtifacts(x, list); return buildStats(x); };
    // one slot: the found piece, what it replaces and what that changes
    const line = (k, i) => {
      const x = mine.artifacts[i], old = mineNow(k, x.slotKey), y = mine.artifacts[old], rest = before[k]?.list.filter(z => z.slotKey !== x.slotKey), a = rest && withPieces(k, y ? [...rest, y] : rest), b = rest && withPieces(k, [...rest, x]);
      return pieceCard(i, {cls: old === i ? 'same' : '', more: old === i ? h('div', {class: 'gear-bar still dim'}, icon('check'), T(before[k].worn ? 'already worn' : 'already in the team'))
        : [a && changes(a, b, 4), h('div', {class: 'instead'}, y ? [h('span', {class: 'dim'}, T('instead of')), suitFace(low(y.setKey)), h('span', {class: 'cut'}, '+' + y.level, ' ', statIcon(GOOD_STAT[y.mainStatKey]), critOf(y) > 0 && h('span', {class: 'dim'}, ' CV ' + point(critOf(y).toFixed(1))))] : h('span', {class: 'dim'}, before[k] ? T('The slot was empty') : m.characters.find(x => x.key === k).own ? '' : T('instead of a standard one')),
          h('button', {type: 'button', class: 'quiet', title: T('Pick again without this artifact'), onclick: guard(() => { picking.out.add(pieceKey(x)); return start(); })}, T('Not this one'))),
        h('div', {class: 'gear-bar still'}, h('span', {class: 'who-wears'}, x.location ? [face(whose(x), 'round'), h('span', {}, T('take from {0}', character(whose(x)).name))] : [h('span', {class: 'badge-icon'}, icon('bag')), h('span', {class: 'dim'}, T('Inventory'))]))]});
    };
    const gun = k => { const w = mine.weapons[guns[k]], old = m.characters.find(x => x.key === k); return h('article', {class: 'gear-card new-arm'}, armFace(w), h('div', {class: 'instead'}, h('span', {class: 'dim'}, T('instead of')), h('span', {class: 'cut'}, old.weapon ? weapon(old.weapon).name + ' R' + old.refine : '—')),
      w.location && wearer(w.location) !== wearer(teamKey(k)) && h('div', {class: 'gear-bar still'}, h('span', {class: 'who-wears'}, face(whose(w), 'round'), h('span', {}, T('take from {0}', character(whose(w)).name))))); };
    const person = k => {
      const x = model.characters.find(x => x.key === k), five = took[k].filter(i => i !== null), fresh = five.filter(i => mineNow(k, mine.artifacts[i].slotKey) !== i), a = buildStats(m.characters.find(x => x.key === k)), b = buildStats(x);
      return h('section', {class: 'stack picked'}, h('div', {class: 'row'}, face(k, 'round'), h('h3', {}, character(k).name), h('span', {class: 'dim'}, setsName(x)), h('span', {class: 'tag'}, T('changed: {0} of 5', fresh.length))), a && fresh.length > 0 && changes(a, b, 9), guns[k] != null && gun(k), h('div', {class: 'cards'}, five.map(i => line(k, i))));
    };
    box.replaceChildren(...[
      ...notes.filter(Boolean).map(t => h('p', {class: 'warn small'}, t)),
      h('div', {class: 'versus'}, h('div', {}, h('span', {class: 'dim small'}, T('Now')), h('b', {class: 'num'}, plays(was) ? int(was.mean) : T('unplayable'))), icon('next'),
        h('div', {}, h('span', {class: 'dim small'}, T('With the found artifacts')), h('b', {class: 'num'}, plays(now) ? int(now.mean) : T('unplayable'), h('small', {class: 'dim'}, ` ± ${int(now.se)} DPS`))),
        diff && h('span', {class: 'gain num ' + (diff[0] > diff[1] ? 'good' : diff[0] < -diff[1] ? 'bad' : 'dim'), title: T('{0} against the team as it is now', (diff[0] > 0 ? '+' : '') + pct(diff[0]))}, (diff[0] > 0 ? '+' : '') + pct(diff[0]))),
      m.characters.some(x => took[x.key] && !x.own) ? h('div', {class: 'note'}, T('Some of these characters had standard artifacts before. Those are often better than real ones, so the number may fall.'))
        : diff && diff[0] <= diff[1] && h('div', {class: 'note'}, T('Nothing better was found: the team is already as good or better.')),
      ...Object.keys(took).sort((a, b) => keys.indexOf(a) - keys.indexOf(b)).map(person),
      empty(T('This is the best found, not a proven limit.')),
      h('div', {class: 'foot'}, check('pi-wear', T('Also mark them as worn in my inventory here (nothing changes in the game)'), false, on => { wear = on; }),
      h('div', {class: 'row'}, h('button', {id: 'pi-use', type: 'button', class: diff && diff[0] < -diff[1] ? '' : 'main', onclick: guard(async () => { shut(); for (const f of Object.values(took)) rememberFive(f.filter(i => i !== null).map(i => mine.artifacts[i])); if (wear) await equip(took, guns); use(model.characters.filter(x => took[x.key]), guns); })}, T('Put into the team')), h('button', {type: 'button', onclick: ask}, T('Back'))))].filter(Boolean));
    $('dialog').scrollTop = 0;
    $('pi-use').focus({preventScroll: true});
  };
  const now = pickOf(e.id);
  if (!now) ask();
  dialog(top, box);
  $('dialog').classList.add('wide-dialog');
  if (now) follow(now);
  // what was pressed to open it, such as the sign in the header, may be gone by the end
  $('dialog').addEventListener('close', () => setTimeout(() => { if (document.activeElement === document.body) focusOn($('ed-pick')); }, 0), {once: true});
}

/** The window with every artifact: a press turns it down for the pick or allows it again. */
function turnDown(back) {
  const v = {set: '', slot: new Set(), only: picking.out.size > 0}, box = h('div', {class: 'cards'}), key = i => pieceKey(mine.artifacts[i]), all = mine.artifacts.map((x, i) => i);
  const card = i => { const c = pieceCard(i, {cls: picking.out.has(key(i)) ? 'refused' : '', open: {name: T('Never take it: {0}', suitName(mine.artifacts[i].setKey)), on: () => { const k = key(i); if (!picking.out.delete(k)) picking.out.add(k); c.classList.toggle('refused', picking.out.has(k)); c.querySelector('.cover').setAttribute('aria-pressed', String(picking.out.has(k))); }}}); c.querySelector('.cover').setAttribute('aria-pressed', String(picking.out.has(key(i)))); return c; };
  const fill = () => {
    const list = all.filter(i => { const x = mine.artifacts[i]; return (!v.set || low(x.setKey) === v.set) && (!v.slot.size || v.slot.has(x.slotKey)) && (!v.only || picking.out.has(key(i))); }).sort((a, b) => critOf(mine.artifacts[b]) - critOf(mine.artifacts[a]));
    if (list.length) grow(box, list, card); else box.replaceChildren(nothing(() => turnDown(back)));
  };
  const only = h('button', {type: 'button', class: 'press', 'aria-pressed': String(v.only), onclick: () => { v.only = !v.only; only.setAttribute('aria-pressed', String(v.only)); fill(); }}, T('Only the turned down'));
  fill();
  dialog(dialogHead(T('Artifacts never to take')), h('div', {class: 'stack'}, empty(T('Press an artifact to keep it out of the pick; press again to allow it.')), h('div', {class: 'list-bar'}, suitPicker(v, () => mine.artifacts, fill), toggles(Object.entries(SLOT).map(([s, n]) => [s, icon(s), T(n)]), v.slot, fill, T('Slot')), only)), box);
  $('dialog').classList.add('wide-dialog', 'tall');
  $('dialog').back = back;
}

/** Mark artifacts as worn. As in the game, whoever loses one gets the one it is swapped for. */
const equip = (took, guns = {}) => changeMine(m => {
  for (const [k, i] of Object.entries(guns)) giveTo(m, 'weapons', i, goodName(teamKey(k)));
  for (const [k, five] of Object.entries(took)) for (const i of five.filter(i => i !== null)) {
    const x = m.artifacts[i], me = mineCharacter(k)?.key || character(k).key || k, name = m.artifacts.find(y => y.location && wearer(y.location) === wearer(teamKey(k)))?.location || (wearer(teamKey(k)) === 'traveler' ? 'Traveler' : me);
    const old = m.artifacts.find(y => y.slotKey === x.slotKey && y.location && wearer(y.location) === wearer(name));
    if (old === x) continue;
    if (old) old.location = x.location;
    x.location = name;
  }
});
