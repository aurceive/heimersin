'use strict';
// Picking artifacts, and weapons if asked, for a team out of the user's own inventory. The rotation and levels stay; the
// module finds the best five for one character (pronoia, search/pick.rs), and this file goes over the characters and their possible sets.
// It runs in this browser on workers. Loaded before base.js and uses its pieces when called.

const SLOTS5 = Object.keys(SLOT);
// the last choices; `out` are the artifacts turned down, by what they are: their numbers change with the inventory
const picking = {sets: 'any', others: false, who: null, level: 0, out: new Set(), arms: false, mains: {}};
/** Main stats allowed for a character: {sands, goblet, circlet}, sets of GOOD names; an empty one allows all. */
const mainsOf = k => picking.mains[k] ||= {sands: new Set(), goblet: new Set(), circlet: new Set()};
const mainFits = (k, x) => !mainsOf(k)[x.slotKey]?.size || mainsOf(k)[x.slotKey].has(x.mainStatKey);
/** Put an owned weapon into a character of a model. */
const armWith = (x, w) => { const key = low(w.key); Object.assign(x, {weapon: key, refine: w.refinement, params: clone(pick[key].params)}); setLevel(x, 'arm', levelOf(w)); return x; };
const turnedDown = () => new Set(mine.artifacts.map((x, i) => i).filter(i => picking.out.has(pieceKey(mine.artifacts[i]))));
let gather = null; // the pick in progress: {stop}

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
/** Pick for the characters `who` of the packed model `m`. `say(done, all, text)` tells the progress. The answer: the new model and
    the chosen artifacts, numbers in `mine.artifacts` by character. `out` holds the numbers that must not be used,
    `level` is the lowest level that will do; with `arms` weapons are chosen too, their numbers in `mine.weapons` come as `guns`. */
async function pickAll({m, lag, who, any, others, out, level = 0, arms: withArms, shares}, run, say) {
  pool ||= makePool();
  const all = mine.artifacts, stats = all.map(x => sumOf([x])), team = new Set(m.characters.map(x => wearer(teamKey(x.key))));
  const home = i => wearer(all[i].location), usable = all.map((x, i) => i).filter(i => SLOTS5.includes(all[i].slotKey) && !out?.has(i) && all[i].level >= level && (others || !all[i].location || team.has(home(i))));
  const worn = k => { const f = Array(5).fill(null); usable.forEach(i => { if (home(i) === wearer(teamKey(k)) && all[i].location && (!who.includes(k) || mainFits(k, all[i]))) f[SLOTS5.indexOf(all[i].slotKey)] = i; }); return f; };
  // whoever is not being fitted but wears real artifacts keeps them
  const kept = new Set(m.characters.filter(x => x.own && !who.includes(x.key)).flatMap(x => worn(x.key)).filter(i => i !== null));
  const now = {...m, characters: m.characters.map(clone)}, tops = {};
  let took;
  const order = [...who].sort((a, b) => (shares?.[b] || 0) - (shares?.[a] || 0));
  let done = 0, total = 0;
  const one = async (k, sets, items, start, most) => {
    const model = {...now, characters: now.characters.map(x => x.key === k ? {...x, sets} : x)};
    const r = await engineAsk({pick: {model, lag, who: k, items: items.map(i => ({slot: SLOTS5.indexOf(all[i].slotKey), set: low(all[i].setKey), stats: stats[i]})), start, most}}, 120);
    return r && {sets, dps: r.dps, five: r.five.map(i => i === null ? null : items[i])};
  };
  const each = async (jobs, f) => {
    total += jobs.length;
    const left = [...jobs], out = [];
    let failed;
    await Promise.all(Array.from({length: Math.min(pool.n, jobs.length)}, async () => {
      while (left.length && !run.stop && !failed) {
        try { const r = await f(left.shift()); if (r) out.push(r); } catch (e) { failed = e; }
        done++;
        say(done, total);
      }
    }));
    if (failed && !run.stop) throw failed;
    return out.sort((a, b) => b.dps - a.dps);
  };
  const free = (k, took) => { const busy = new Set([...kept, ...Object.entries(took).filter(([c]) => c !== k).flatMap(([, f]) => f)]); return usable.filter(i => !busy.has(i) && mainFits(k, all[i])); };
  /** Owned weapons this character could take, one of every kind; a copy that a teammate holds is not free. */
  const armsFor = (k, guns) => {
    const x = now.characters.find(y => y.key === k), seen = new Set(), mates = now.characters.filter(y => y.key !== k);
    return mine.weapons.map((w, i) => i).filter(i => {
      const w = mine.weapons[i], key = low(w.key), id = [key, w.refinement, ...levelOf(w)].join();
      if (pick[key]?.class !== pick[x.key].class || !others && w.location && !team.has(wearer(w.location)) || Object.entries(guns).some(([c, j]) => c !== k && j === i)) return false;
      // teammates who keep their weapon may hold this very copy
      const holds = mates.filter(y => guns[y.key] == null && y.weapon === key).length, spare = mine.weapons.filter((z, j) => low(z.key) === key && !Object.values(guns).includes(j)).length;
      if (holds >= spare || x.weapon === key && x.refine === w.refinement && (x.arm || [90, 90]) + '' === levelOf(w) + '' || seen.has(id)) return false;
      return seen.add(id);
    });
  };
  /** Try other weapons on what the character wears now, then fit artifacts to the two best: {gun, r}, or nothing better. */
  const rearm = async (k, took, guns, best) => {
    const at = now.characters.findIndex(x => x.key === k), was = now.characters[at], items = free(k, took), sets = was.sets, start = local(took[k], items), dressed = i => armWith(clone(was), mine.weapons[i]);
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
    say(done, total, k);
    if (tops[k]) return (await each([was, ...tops[k].filter(s => !same(s, was))], s => one(k, s, items, from(s), 12)))[0];
    const list = items.map(i => ({slot: all[i].slotKey, set: low(all[i].setKey)})), choices = any ? setChoices(list) : [was];
    const rough = await each(choices.some(s => same(s, was)) || !from(was) ? choices : [was, ...choices], s => one(k, s, items, from(s), any ? 3 : 24));
    if (rough.length) tops[k] = rough.slice(0, 6).map(r => r.sets);
    return any && rough.length ? (await each(rough.slice(0, 3), r => one(k, r.sets, items, local(r.five, items), 24)))[0] : rough[0];
  };
  /** Go over the characters until nothing improves. */
  const climb = async (took, rounds, best = 0) => {
    const guns = {};
    const put = (k, r) => { took[k] = r.five; Object.assign(now.characters.find(x => x.key === k), {sets: r.sets, own: sumOf(r.five.filter(i => i !== null).map(i => all[i]))}); best = r.dps; };
    for (let round = 0, better = true; better && round < rounds; round++) {
      better = false;
      for (const k of order) {
        const r = await fit(k, took, took[k]);
        if (run.stop) return null;
        if (!r && !took[k]) throw new Error(any ? T('No artifacts in the inventory let {0} play this rotation.', character(k).name) : T('The inventory has no pieces of these sets for {0} that let the rotation play.', character(k).name));
        if (r && (!took[k] || r.dps > best * 1.0002)) { put(k, r); better = true; }
        const other = withArms && await rearm(k, took, guns, best);
        if (run.stop) return null;
        if (other) { guns[k] = other.gun; put(k, other.r); better = true; }
      }
      if (who.length < 2 && !withArms) break;
    }
    return {dps: best, took, guns, characters: now.characters};
  };
  // from what is worn now, everyone else's artifacts staying where they are
  const start = Object.fromEntries(who.map(k => [k, worn(k)])), real = m.characters.filter(x => who.includes(x.key)).every(x => x.own && start[x.key].every(i => i !== null) && sameSums(x.own, sumOf(start[x.key].map(i => all[i]))));
  const [base] = real ? await engineAsk({eval: {items: [m], lag, rolls: 24, detail: false}}, 120) : [];
  let found = base && !base.error && 2 * base.whole >= 24 ? await climb({...start}, 3, base.mean) : null;
  if (run.stop) return null;
  // and from nothing: the first to choose may take what a teammate wears
  if (who.length > 1 || !found) {
    now.characters = m.characters.map(clone);
    try { const other = await climb({}, 3); if (other && (!found || other.dps > found.dps)) found = other; } catch (e) { if (!found) throw e; }
  }
  if (run.stop) return null;
  [now.characters, took] = [found.characters, found.took];
  return {model: now, took, guns: found.guns};
}

/** The window: what to fit, the progress and the answer. `use(characters)` puts the found builds into the team. */
let openMains = false;
function pickDialog({m, lag, detail, use}) {
  const keys = m.characters.map(x => x.key), chosen = new Set(picking.who?.filter(k => keys.includes(k)).length ? picking.who.filter(k => keys.includes(k)) : keys.filter(k => mineCharacter(k)).length ? keys.filter(k => mineCharacter(k)) : keys);
  const box = h('div', {class: 'stack'}), check = (id, label, on, put) => h('label', {class: 'check'}, h('input', {id, type: 'checkbox', checked: on, onchange: e => put(e.target.checked)}), label);
  const knownArms = mine.weapons.filter(w => pick[low(w.key)]).length, top = dialogHead(T('Pick my artifacts')), stock = l => mine.artifacts.filter(x => x.level >= l && !picking.out.has(pieceKey(x))).length;
  const again = () => { dialog(top, box); $('dialog').classList.add('wide-dialog'); ask(); };
  const ask = () => box.replaceChildren(...[
    h('p', {class: 'dim'}, T('Finds the best artifacts from your inventory for this rotation. Levels and the rotation itself stay the same.')),
    h('div', {class: 'stack'}, h('b', {}, T('For whom')), h('div', {class: 'who'}, keys.map(k => h('button', {id: 'pi-' + k, type: 'button', class: 'pick-who', 'aria-pressed': String(chosen.has(k)), onclick: e => { if (!chosen.delete(k)) chosen.add(k); e.currentTarget.setAttribute('aria-pressed', String(chosen.has(k))); }}, face(k, 'round'), h('span', {class: 'cut'}, character(k).name), icon('check'))))),
    h('div', {class: 'fields two'}, picker(T('Artifact sets'), [['any', T('try all sets')], ['same', T('keep the sets of the team')]], picking.sets, v => { picking.sets = v; }), picker(T('Artifact level'), [[0, T('any')], [16, T('+16 and up')], [20, '+20']].map(([l, t]) => [l, `${t} · ${int(stock(l))}`]), picking.level, v => { picking.level = +v; })),
    h('div', {class: 'row'}, h('span', {class: 'dim'}, T('Never take: {0}', many(turnedDown().size, 'artifact', 'artifacts'))), h('button', {id: 'pi-out', type: 'button', class: 'quiet', onclick: () => turnDown(again)}, T('Choose')), turnedDown().size > 0 && h('button', {type: 'button', class: 'quiet', onclick: () => { picking.out.clear(); ask(); }}, T('Allow them again'))),
    h('details', {class: 'pi-mains', open: openMains, ontoggle: e => { openMains = e.currentTarget.open; }}, h('summary', {}, T('Main stats')), empty(T('Nothing pressed allows everything.')), keys.map(k => h('div', {class: 'main-row'}, h('span', {class: 'try-who'}, face(k, 'round'), h('b', {class: 'cut'}, character(k).name)), ['sands', 'goblet', 'circlet'].map(s => { const has = MAINS[s].filter(q => mine.artifacts.some(x => x.slotKey === s && x.mainStatKey === q)); return h('span', {class: 'row tight'}, icon(s), toggles(has.map(q => [q, statIcon(GOOD_STAT[q]), `${T(SLOT[s])}: ${stat(GOOD_STAT[q])}`]), mainsOf(k)[s], () => {}, `${character(k).name}, ${T(SLOT[s])}`)); })))),
    check('pi-arms', T('Pick weapons too, from the ones you have'), picking.arms, on => { picking.arms = on; }),
    knownArms < mine.weapons.length && h('p', {class: 'dim small'}, T('The simulator knows {0} of your {1} weapons; the rest are skipped.', knownArms, mine.weapons.length)),
    check('pi-others', T('Also take what characters outside the team wear'), picking.others, on => { picking.others = on; }),
    h('div', {class: 'row'}, h('button', {id: 'pi-start', type: 'button', class: 'main', onclick: guard(start)}, icon('flower'), T('Pick')))].filter(Boolean));
  const start = async () => {
    if (!chosen.size) throw new Error(T('Choose at least one character.'));
    picking.who = [...chosen];
    const run = gather = {stop: false}, d = $('dialog'), bar = h('i', {style: 'width:0%'}), line = h('span', {'aria-live': 'polite'}), num = h('span', {class: 'dim num'});
    d.addEventListener('close', () => { run.stop = true; }, {once: true});
    box.replaceChildren(h('div', {class: 'progress'}, bar), h('div', {class: 'row spread'}, line, num), h('div', {class: 'row'}, h('button', {type: 'button', onclick: () => { run.stop = true; ask(); }}, T('Stop'))));
    try {
      const got = await pickAll({m, lag, who: picking.who, any: picking.sets === 'any', others: picking.others, out: turnedDown(), level: picking.level, arms: picking.arms, shares: detail?.characters}, run, (a, b, k) => { bar.style.width = `${b ? a / b * 100 : 0}%`; num.textContent = T('{0} of {1}', a, b); if (k) line.textContent = character(k).name; });
      if (!got || run.stop) return;
      line.textContent = T('Checking in 300 fights…');
      const [was, now] = await engineAsk({eval: {items: [m, got.model], lag, rolls: 300, detail: false}}, 120);
      if (now.error) throw new Error(explain(now.error));
      if (!run.stop) show(got, was, now);
    } catch (e) { if (!run.stop) box.replaceChildren(h('div', {class: 'note'}, e.message), h('div', {class: 'row'}, h('button', {type: 'button', onclick: ask}, T('Back')))); }
  };
  const show = ({model, took, guns}, was, now) => {
    let wear = false;
    const plays = x => !x.error && 2 * x.whole >= x.each.length, diff = plays(was) && plays(now) && versus(now.each, was.each);
    const mineNow = (k, slot) => mine.artifacts.findIndex(y => y.slotKey === slot && y.location && wearer(y.location) === wearer(teamKey(k)));
    // one slot: the found piece, what it replaces and what that changes
    const line = (k, i) => {
      const x = mine.artifacts[i], old = mineNow(k, x.slotKey), y = mine.artifacts[old], rest = wornBy('artifacts', teamKey(k)).filter(z => z.slotKey !== x.slotKey), a = characterStats(teamKey(k), y ? [...rest, y] : rest), b = characterStats(teamKey(k), [...rest, x]);
      return pieceCard(i, {cls: old === i ? 'same' : '', more: old === i ? h('div', {class: 'gear-bar still dim'}, icon('check'), T('already worn'))
        : [a && changes(a, b, 4), h('div', {class: 'instead'}, y ? [h('span', {class: 'dim'}, T('instead of')), suitFace(low(y.setKey)), h('span', {class: 'cut'}, '+' + y.level, ' ', statIcon(GOOD_STAT[y.mainStatKey]), critOf(y) > 0 && h('span', {class: 'dim'}, ' CV ' + point(critOf(y).toFixed(1))))] : h('span', {class: 'dim'}, T('The slot was empty')),
          h('button', {type: 'button', class: 'quiet', title: T('Pick again without this artifact'), onclick: guard(() => { picking.out.add(pieceKey(x)); return start(); })}, T('Not this one'))),
        h('div', {class: 'gear-bar still'}, h('span', {class: 'who-wears'}, x.location ? [face(whose(x), 'round'), h('span', {}, T('take from {0}', character(whose(x)).name))] : [h('span', {class: 'badge-icon'}, icon('bag')), h('span', {class: 'dim'}, T('Inventory'))]))]});
    };
    const gun = k => { const w = mine.weapons[guns[k]], old = m.characters.find(x => x.key === k); return h('article', {class: 'gear-card new-arm'}, armFace(w), h('div', {class: 'instead'}, h('span', {class: 'dim'}, T('instead of')), h('span', {class: 'cut'}, old.weapon ? weapon(old.weapon).name + ' R' + old.refine : '—')),
      w.location && wearer(w.location) !== wearer(teamKey(k)) && h('div', {class: 'gear-bar still'}, h('span', {class: 'who-wears'}, face(whose(w), 'round'), h('span', {}, T('take from {0}', character(whose(w)).name))))); };
    const person = k => {
      const x = model.characters.find(x => x.key === k), five = took[k].filter(i => i !== null), fresh = five.filter(i => mineNow(k, mine.artifacts[i].slotKey) !== i), a = characterStats(teamKey(k)), b = characterStats(teamKey(k), five.map(i => mine.artifacts[i]));
      return h('section', {class: 'stack picked'}, h('div', {class: 'row'}, face(k, 'round'), h('h3', {}, character(k).name), h('span', {class: 'dim'}, setsName(x)), h('span', {class: 'tag'}, T('changed: {0} of 5', fresh.length))), a && fresh.length > 0 && changes(a, b, 9), guns[k] != null && gun(k), h('div', {class: 'cards'}, five.map(i => line(k, i))));
    };
    box.replaceChildren(...[
      h('div', {class: 'versus'}, h('div', {}, h('span', {class: 'dim small'}, T('Now')), h('b', {class: 'num'}, plays(was) ? int(was.mean) : T('unplayable'))), icon('next'),
        h('div', {}, h('span', {class: 'dim small'}, T('With the found artifacts')), h('b', {class: 'num'}, plays(now) ? int(now.mean) : T('unplayable'), h('small', {class: 'dim'}, ` ± ${int(now.se)} DPS`))),
        diff && h('span', {class: 'gain num ' + (diff[0] > diff[1] ? 'good' : diff[0] < -diff[1] ? 'bad' : 'dim'), title: T('{0} against the team as it is now', (diff[0] > 0 ? '+' : '') + pct(diff[0]))}, (diff[0] > 0 ? '+' : '') + pct(diff[0]))),
      m.characters.some(x => took[x.key] && !x.own) ? h('div', {class: 'note'}, T('Some of these characters had standard artifacts before. Those are often better than real ones, so the number may fall.'))
        : diff && diff[0] <= diff[1] && h('div', {class: 'note'}, T('Nothing better was found: the team is already as good or better.')),
      ...Object.keys(took).sort((a, b) => keys.indexOf(a) - keys.indexOf(b)).map(person),
      empty(T('This is the best found, not a proven limit.')),
      h('div', {class: 'foot'}, check('pi-wear', T('Also mark them as worn in my inventory here (nothing changes in the game)'), false, on => { wear = on; }),
      h('div', {class: 'row'}, h('button', {id: 'pi-use', type: 'button', class: 'main', onclick: guard(async () => { shut(); for (const f of Object.values(took)) rememberFive(f.filter(i => i !== null).map(i => mine.artifacts[i])); if (wear) await equip(took, guns); use(model.characters.filter(x => took[x.key])); })}, T('Put into the team')), h('button', {type: 'button', onclick: ask}, T('Back'))))].filter(Boolean));
    $('dialog').scrollTop = 0;
  };
  ask();
  dialog(top, box);
  $('dialog').classList.add('wide-dialog');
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
