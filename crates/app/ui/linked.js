'use strict';
// Every character of an own team has a source (docs/pages.md). A linked one (`linked`) follows the inventory: level, constellation,
// talents, the weapon and the artifacts are read from there every time, and what is changed on their page changes the inventory. A
// theoretical one is a free copy that never follows anything. While `linked` is absent nobody has chosen, and the character becomes
// linked by itself once they are exactly as in the inventory. `false` is a choice on the page or a team that was stored without a source. The kind of the team
// follows from its characters: all linked, some or none.
//
// A linked character has what they wear, or what this team has picked for them: then `picked` names the things,
// {weapon, artifacts}, by what they are, because their numbers in the inventory change. Loaded before base.js and uses its pieces when called.

/** A stored model without what only this page needs. */
const bareModel = m => ({...m, characters: m.characters.map(({linked, picked, ...x}) => x)});
const kindOf = m => { const n = m.characters.filter(x => x.linked).length; return !n ? 'free' : n === m.characters.length ? 'mine' : 'mixed'; };
const armKey = w => [low(w.key), w.refinement, ...levelOf(w)].join(), armOf = x => [x.weapon, x.refine, ...(x.arm || [90, 90])].join();
const playsArm = (x, w) => !!w && pick[low(w.key)]?.class === pick[x.key].class;

/** The number of the owned weapon a linked character has, or -1. A picked one may have been leveled since. */
function heldArm(x) {
  const all = mine.weapons, mineToo = w => w.location && wearer(w.location) === wearer(teamKey(x.key)), worn = all.findIndex(mineToo), key = x.picked?.weapon;
  if (!key) return worn;
  const [name, refine, level] = key.split(','), first = f => { const v = all.map((w, i) => i).filter(i => f(all[i])); return v.find(i => i === worn) ?? v.sort((a, b) => all[a].level - all[b].level)[0] ?? -1; };
  const same = first(w => armKey(w) === key), grown = same < 0 ? first(w => low(w.key) === name && w.refinement >= +refine && w.level >= +level) : same;
  return grown < 0 ? worn : grown;
}
/** The artifact that `key` named, maybe leveled since. */
function pieceBy(key) {
  const same = mine.artifacts.find(y => pieceKey(y) === key);
  if (same) return same;
  const [set, slot, level, main, ...rest] = key.split(','), subs = rest.map(s => s.match(/^([A-Za-z_]+)([\d.]+)$/)).filter(Boolean);
  return mine.artifacts.filter(y => y.setKey === set && y.slotKey === slot && y.mainStatKey === main && y.level >= +level && subs.length > 2 && subs.every(([, k, n]) => (y.substats.find(s => s.key === k)?.value ?? -1) >= n - .11)).sort((a, b) => a.level - b.level)[0];
}
/** The artifacts a linked character has. Of the picked ones those that are gone from the inventory are left out. */
function heldPieces(x) {
  const list = (x.picked?.artifacts || []).map(pieceBy).filter(Boolean);
  return list.length ? list : wornBy('artifacts', x.key);
}
const sameList = (a, b) => a.length === b.length && a.every(x => b.includes(x));
/** Bring a linked character up to the inventory. One who is no longer there stays as they were. */
function syncMine(x) {
  if (!geared(x.key)) return {weapon: [], sets: []};
  const worn = wornBy('artifacts', x.key), list = heldPieces(x), arm = mine.weapons[heldArm(x)], left = wearMine(x, list, arm), picked = {};
  if (!list.length) delete x.own;
  if (x.picked?.weapon && arm && !wornBy('weapons', x.key).includes(arm)) picked.weapon = armKey(arm);
  if (x.picked?.artifacts && !sameList(list, worn)) picked.artifacts = list.map(pieceKey);
  if (Object.keys(picked).length) x.picked = picked; else delete x.picked;
  return left;
}
/** Is the character exactly as in the inventory: their own levels, an owned weapon and owned artifacts? Then `picked` is written
    down. What the simulator does not know, or an empty slot, does not count against it: the page tells about those. */
function fromMine(x) {
  if (!geared(x.key)) return false;
  const c = mineCharacter(x.key), y = clone(x), worn = wornBy('weapons', x.key)[0], picked = {};
  wearMine(y);
  if (![c.constellation, consOf(x.key)].includes(x.cons) || x.talents + '' !== y.talents + '' || (x.level || [90, 90]) + '' !== (y.level || [90, 90]) + '') return false;
  if (!playsArm(x, worn) || armKey(worn) !== armOf(x)) {
    if (mine.weapons.some(w => armKey(w) === armOf(x))) picked.weapon = armOf(x); else if (playsArm(x, worn)) return false;
  }
  const five = piecesOf(x);
  if (x.own ? !five : wornBy('artifacts', x.key).length) return false;
  if (five && !five.worn) picked.artifacts = five.list.map(pieceKey);
  if (Object.keys(picked).length) x.picked = picked; else delete x.picked;
  return true;
}
/** After a change of the open team: `was` are its characters before, as text. Settles the source of those who changed, and answers
    whom the change took away from the inventory. */
function settleSources(m, was) {
  const loose = [];
  for (const x of m.characters) {
    if (was.includes(JSON.stringify(x)) || fits(x)) continue;
    if (x.linked) { loose.push(x.key); delete x.linked; }
    unpick(x);
  }
  return loose;
}
/** Link the character if nothing speaks against it. */
const fits = x => x.linked !== false && fromMine(x) && (x.linked = true);
/** A theoretical character remembers picked pieces like any other: by their sum. */
function unpick(x) {
  if (x.picked?.artifacts) rememberFive(heldPieces(x));
  delete x.picked;
}
/** A choice on the page: for one character, or for everyone it is possible for. */
const link1 = x => { if (!geared(x.key)) return; x.linked = true; if (!fromMine(x)) { delete x.picked; syncMine(x); } };
function setSource(on, k) {
  const e = ed, was = new Map(e.model.characters.map(x => [x.key, buildSum(x)])), before = JSON.stringify(e.model);
  change(m => { for (const x of m.characters) if (!k || x.key === k) { if (on) link1(x); else x.linked = false; } });
  const lost = e.model.characters.filter(x => was.get(x.key) !== buildSum(x)).map(x => x.key);
  if (lost.length) say(T('The build is taken from the inventory: {0}', teamNames(lost)), T('Undo'), () => { if (ed === e && e.past.at(-1) === before) undo(); });
}

/** Linked characters of the open team follow the inventory. It is not a step of Undo: there is nothing to go back to. */
function follow() {
  const next = clone(ed.model.characters), left = next.filter(x => x.linked).map(syncMine);
  // Undo and a pick bring an older or a slightly different build, and only a new inventory is a change of its own
  const news = ed.mine && ed.mine !== mine;
  ed.mine = mine;
  if (sameBuild(next, ed.model.characters)) return;
  if (news) jumped({...ed.model, characters: next});
  ed.model.characters = next;
  // the pick knows the pieces of a build by their sum, and a leveled one has another
  for (const x of next) if (x.picked?.artifacts) rememberFive(heldPieces(x));
  ed.tag = null;
  unknownSets([...new Set(left.flatMap(l => l.sets))]);
  touched(false);
}
const buildSum = x => JSON.stringify([x.cons, x.talents, x.level || [90, 90], armOf(x), sumKey(x.own || {}), x.sets.map(s => [s.key, s.count])]);
/** A stored team as it is now: one that is not open may be behind the inventory. Then `old` is true: the number is of before. */
function current(x) {
  if (kindOf(x.model) === 'free') return x;
  const characters = x.model.characters.map(y => {
    const z = clone(y);
    if (z.linked) syncMine(z);
    // a constellation the simulator lacks: it is counted with a lower one
    if (y.cons < z.cons) z.cons = y.cons;
    return z;
  });
  return {...x, model: {...x.model, characters}, old: characters.some((y, i) => buildSum(y) !== buildSum(x.model.characters[i]))};
}
/** Stored teams as they are read. A character without a source, such as any from before there were sources, stays theoretical: a
    linked one would lose the saved build at the next change of the inventory, and nobody has asked for that. */
const settleOwn = items => items.map(x => ({...x, model: {...x.model, characters: x.model.characters.map(y => ({...y, linked: y.linked ?? false}))}}));

// ---------------------------------------------------------------------------------------------
// On the page

const KINDS = {mine: ['bag', 'From my inventory', 'Levels, constellations and gear follow your inventory. A change made here changes the inventory too.'],
  mixed: ['twins', 'Mixed', 'Some characters follow your inventory, the others stay as you set them.'],
  free: ['pencil', 'Theoretical', 'A free copy: any level, constellation and gear. It does not follow the inventory and does not change it.']};
/** The switch between the two sources, for the character `x` or for the whole team. Without an inventory everything is theoretical
    and there is nothing to choose. */
function sourceSwitch(m, x) {
  const list = x ? [x] : m.characters, now = kindOf({characters: list});
  if (!hasMine() && now === 'free') return null;
  const lack = list.filter(y => !y.linked && !geared(y.key)).map(y => y.key), none = list.every(y => !y.linked && !geared(y.key)), id = x ? `ed-${x.key}-from-` : 'ed-from-';
  return h('div', {class: 'row'}, h('div', {class: 'seg', role: 'group', 'aria-label': x ? T('Where the build comes from') : T('Where the builds come from')}, ['mine', 'free'].map(k => { const [ic, name, about] = KINDS[k]; return h('button', {id: id + k, type: 'button', title: T(about), 'aria-pressed': String(now === k), disabled: k === 'mine' && none, onclick: () => { if (now !== k) setSource(k === 'mine', x?.key); }}, icon(ic), T(name)); })),
    now === 'mixed' && h('span', {class: 'tag', title: T(KINDS.mixed[2])}, icon('twins'), T('Mixed: {0} of {1} from the inventory', list.filter(y => y.linked).length, list.length)),
    lack.length > 0 && h('span', {class: 'dim small'}, T('No gear in the inventory: {0}', teamNames(lack))));
}
/** The source on a member's card. */
const sourceTag = x => (hasMine() || x.linked) && (([ic, name, about]) => h('span', {class: 'tag', title: T(about)}, icon(ic), ' ', T(name)))(KINDS[x.linked ? 'mine' : 'free']);
/** Why the number of a linked character is not quite theirs, whether they have what they wear or what was picked for this team. */
function linkedGaps(x) {
  if (!geared(x.key)) return [T('not in the inventory with their gear, counted with the last known build')];
  const list = heldPieces(x), arm = mine.weapons[heldArm(x)];
  return gapsOf(x, wearMine(clone(x), list, arm), arm, list.length);
}
/** What of a linked character stands in for their own: the name of the weapon the simulator lacks and the constellation of the
    inventory, each only if something else is counted. It is shown right on the thing. */
function standIns(x) {
  if (!x.linked || !geared(x.key)) return {};
  const c = mineCharacter(x.key).constellation, arm = mine.weapons[heldArm(x)];
  return {weapon: arm && !playsArm(x, arm) ? weapon(low(arm.key)).name : '', cons: c > x.cons ? T('yours is C{0}', c) : ''};
}
const insteadOf = name => name && h('p', {class: 'dim small stand-in'}, T('instead of your {0}', name));
/** One thing in two hands: possible when builds were picked at different times. */
function sharedThings(m) {
  const seen = new Set(), twice = new Set();
  for (const x of m.characters.filter(y => y.linked)) for (const y of [mine.weapons[heldArm(x)], ...heldPieces(x)]) if (y) { if (seen.has(y)) twice.add(y); seen.add(y); }
  return [...twice].map(y => y.setKey ? suitName(y.setKey) + ', ' + T(SLOT[y.slotKey]) : weapon(low(y.key)).name);
}
