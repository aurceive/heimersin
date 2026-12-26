'use strict';
// Picking artifacts for a team out of the user's own inventory. The rotation, weapons and levels stay; the module finds the
// best five for one character (pronoia, search/pick.rs), and this file goes over the characters and their possible sets.
// It runs in this browser on workers. Loaded before base.js and uses its pieces when called.

const SLOTS5 = Object.keys(SLOT);
const picking = {sets: 'any', others: false, who: null}; // the last choices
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
    the chosen artifacts, numbers in `mine.artifacts` by character. */
async function pickAll({m, lag, who, any, others, shares}, run, say) {
  pool ||= makePool();
  const all = mine.artifacts, stats = all.map(x => sumOf([x])), team = new Set(m.heroes.map(x => wearer(inSquad(x.key))));
  const home = i => wearer(all[i].location), usable = all.map((x, i) => i).filter(i => SLOTS5.includes(all[i].slotKey) && (others || !all[i].location || team.has(home(i))));
  const worn = k => { const f = Array(5).fill(null); usable.forEach(i => { if (home(i) === wearer(inSquad(k)) && all[i].location) f[SLOTS5.indexOf(all[i].slotKey)] = i; }); return f; };
  // whoever is not being fitted but wears real artifacts keeps them
  const kept = new Set(m.heroes.filter(x => x.own && !who.includes(x.key)).flatMap(x => worn(x.key)).filter(i => i !== null));
  const now = {...m, heroes: m.heroes.map(clone)}, tops = {};
  let took;
  const order = [...who].sort((a, b) => (shares?.[b] || 0) - (shares?.[a] || 0));
  let done = 0, total = 0;
  const one = async (k, sets, items, start, most) => {
    const model = {...now, heroes: now.heroes.map(x => x.key === k ? {...x, sets} : x)};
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
  const free = (k, took) => { const busy = new Set([...kept, ...Object.entries(took).filter(([c]) => c !== k).flatMap(([, f]) => f)]); return usable.filter(i => !busy.has(i)); };
  const local = (five, items) => { const f = five.map(i => i === null ? null : items.indexOf(i)); return f.includes(-1) ? null : f; };
  const setsOf = k => now.heroes.find(x => x.key === k).sets, same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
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
    const put = (k, r) => { took[k] = r.five; Object.assign(now.heroes.find(x => x.key === k), {sets: r.sets, own: sumOf(r.five.filter(i => i !== null).map(i => all[i]))}); best = r.dps; };
    for (let round = 0, better = true; better && round < rounds; round++) {
      better = false;
      for (const k of order) {
        const r = await fit(k, took, took[k]);
        if (run.stop) return null;
        if (!r && !took[k]) throw new Error(any ? T('No artifacts in the inventory let {0} play this rotation.', hero(k).name) : T('The inventory has no pieces of these sets for {0} that let the rotation play.', hero(k).name));
        if (r && (!took[k] || r.dps > best * 1.0002)) { put(k, r); better = true; }
      }
      if (who.length < 2) break;
    }
    return {dps: best, took, heroes: now.heroes};
  };
  // from what is worn now, everyone else's artifacts staying where they are
  const start = Object.fromEntries(who.map(k => [k, worn(k)])), real = m.heroes.filter(x => who.includes(x.key)).every(x => x.own && start[x.key].every(i => i !== null) && sameSums(x.own, sumOf(start[x.key].map(i => all[i]))));
  const [base] = real ? await engineAsk({eval: {items: [m], lag, rolls: 24, detail: false}}, 120) : [];
  let found = base && !base.error && 2 * base.whole >= 24 ? await climb({...start}, 3, base.mean) : null;
  if (run.stop) return null;
  // and from nothing: the first to choose may take what a teammate wears
  if (who.length > 1 || !found) {
    now.heroes = m.heroes.map(clone);
    try { const other = await climb({}, 3); if (other && (!found || other.dps > found.dps)) found = other; } catch (e) { if (!found) throw e; }
  }
  if (run.stop) return null;
  [now.heroes, took] = [found.heroes, found.took];
  return {model: now, took};
}

/** The window: what to fit, the progress and the answer. `use(heroes)` puts the found builds into the team. */
function pickDialog({m, lag, detail, use}) {
  const keys = m.heroes.map(x => x.key), chosen = new Set(picking.who?.filter(k => keys.includes(k)).length ? picking.who.filter(k => keys.includes(k)) : keys.filter(k => mineHero(k)).length ? keys.filter(k => mineHero(k)) : keys);
  const box = h('div', {class: 'stack'}), check = (id, label, on, put) => h('label', {class: 'check'}, h('input', {id, type: 'checkbox', checked: on, onchange: e => put(e.target.checked)}), label);
  const top = h('div', {class: 'row spread'}, h('h2', {}, T('Pick my artifacts')), h('button', {type: 'button', onclick: shut}, T('Close')));
  const ask = () => box.replaceChildren(
    h('p', {class: 'dim'}, T('Finds the best artifacts from your inventory for this rotation. Weapons, levels and the rotation itself stay the same.')),
    h('div', {class: 'stack'}, h('b', {}, T('For whom')), h('div', {class: 'row'}, keys.map(k => check('pi-' + k, hero(k).name, chosen.has(k), on => { if (on) chosen.add(k); else chosen.delete(k); })))),
    h('div', {class: 'fields two'}, picker(T('Artifact sets'), [['any', T('try all sets')], ['same', T('keep the sets of the team')]], picking.sets, v => { picking.sets = v; })),
    check('pi-others', T('Also take artifacts worn by characters outside the team'), picking.others, on => { picking.others = on; }),
    h('div', {class: 'row'}, h('button', {id: 'pi-start', type: 'button', class: 'main', onclick: guard(start)}, T('Pick'))));
  const start = async () => {
    if (!chosen.size) throw new Error(T('Choose at least one character.'));
    picking.who = [...chosen];
    const run = gather = {stop: false}, d = $('dialog'), bar = h('i', {style: 'width:0%'}), line = h('span', {'aria-live': 'polite'}), num = h('span', {class: 'dim num'});
    d.addEventListener('close', () => { run.stop = true; }, {once: true});
    box.replaceChildren(h('div', {class: 'progress'}, bar), h('div', {class: 'row spread'}, line, num), h('div', {class: 'row'}, h('button', {type: 'button', onclick: () => { run.stop = true; ask(); }}, T('Stop'))));
    try {
      const got = await pickAll({m, lag, who: picking.who, any: picking.sets === 'any', others: picking.others, shares: detail?.heroes}, run, (a, b, k) => { bar.style.width = `${b ? a / b * 100 : 0}%`; num.textContent = T('{0} of {1}', a, b); if (k) line.textContent = hero(k).name; });
      if (!got || run.stop) return;
      line.textContent = T('Checking in 300 fights…');
      const [was, now] = await engineAsk({eval: {items: [m, got.model], lag, rolls: 300, detail: false}}, 120);
      if (now.error) throw new Error(explain(now.error));
      if (!run.stop) show(got, was, now);
    } catch (e) { if (!run.stop) box.replaceChildren(h('div', {class: 'note'}, e.message), h('div', {class: 'row'}, h('button', {type: 'button', onclick: ask}, T('Back')))); }
  };
  const show = ({model, took}, was, now) => {
    let wear = false;
    const plays = x => !x.error && 2 * x.whole >= x.each.length, diff = plays(was) && plays(now) && versus(now.each, was.each);
    const line = (k, i) => {
      const x = mine.artifacts[i], from = x.location && wearer(x.location);
      return h('section', {class: 'card piece'}, h('div', {class: 'row spread'}, h('b', {}, suits[low(x.setKey)]?.name || x.setKey), h('span', {class: 'num'}, '+' + x.level)), h('div', {class: 'small'}, T(SLOT[x.slotKey]), ', ', stat(GOOD_STAT[x.mainStatKey]) || x.mainStatKey),
        h('div', {class: 'small dim subs2'}, x.substats.filter(s => s.key).map(s => h('span', {}, statText(s.key, s.value)))), h('div', {class: 'small'}, from === wearer(inSquad(k)) ? h('span', {class: 'dim'}, T('already worn')) : h('b', {class: 'good'}, from ? T('take from {0}', hero(whose(x)).name) : T('not equipped'))));
    };
    box.replaceChildren(...[
      h('div', {class: 'row'}, h('b', {class: 'dps'}, plays(now) ? int(now.mean) : T('unplayable')), h('span', {class: 'dim num'}, `± ${int(now.se)} DPS`), diff && h('span', {class: 'num ' + (diff[0] > diff[1] ? 'good' : diff[0] < -diff[1] ? 'bad' : 'dim')}, T('{0} against the team as it is now', (diff[0] > 0 ? '+' : '') + pct(diff[0])))),
      m.heroes.some(x => took[x.key] && !x.own) ? h('div', {class: 'note'}, T('Some of these characters had standard artifacts before. Those are often better than real ones, so the number may fall.'))
        : diff && diff[0] <= diff[1] && h('div', {class: 'note'}, T('Nothing better was found: the team is already as good or better.')),
      ...Object.keys(took).sort((a, b) => keys.indexOf(a) - keys.indexOf(b)).map(k => { const x = model.heroes.find(x => x.key === k); return h('div', {class: 'stack'}, h('div', {class: 'row'}, face(k, 'round'), h('b', {}, hero(k).name), h('span', {class: 'dim'}, setsName(x)), h('span', {class: 'dim small'}, T('changed: {0} of 5', took[k].filter(i => i !== null && (!mine.artifacts[i].location || wearer(mine.artifacts[i].location) !== wearer(inSquad(k)))).length))), h('div', {class: 'pieces'}, took[k].filter(i => i !== null).map(i => line(k, i)))); }),
      empty(T('This is the best found, not a proven limit.')),
      check('pi-wear', T('Also mark them as worn in my inventory here (nothing changes in the game)'), false, on => { wear = on; }),
      h('div', {class: 'row'}, h('button', {id: 'pi-use', type: 'button', class: 'main', onclick: guard(async () => { shut(); if (wear) await equip(took); use(model.heroes.filter(x => took[x.key])); })}, T('Put into the team')), h('button', {type: 'button', onclick: ask}, T('Back')))].filter(Boolean));
    $('dialog').scrollTop = 0;
  };
  ask();
  dialog(top, box);
}

/** Mark artifacts as worn. As in the game, whoever loses one gets the one it is swapped for. */
const equip = took => changeMine(m => {
  for (const [k, five] of Object.entries(took)) for (const i of five.filter(i => i !== null)) {
    const x = m.artifacts[i], me = mineHero(k)?.key || hero(k).key || k, name = m.artifacts.find(y => y.location && wearer(y.location) === wearer(inSquad(k)))?.location || (wearer(inSquad(k)) === 'traveler' ? 'Traveler' : me);
    const old = m.artifacts.find(y => y.slotKey === x.slotKey && y.location && wearer(y.location) === wearer(name));
    if (old === x) continue;
    if (old) old.location = x.location;
    x.location = name;
  }
});
