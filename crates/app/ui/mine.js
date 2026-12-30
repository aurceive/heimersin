'use strict';
// What the user owns in the game: characters, weapons and artifacts, in the GOOD format that scanners and Genshin Optimizer
// use. It is kept in the browser only, in the app and on the site alike, so the page reminds about a copy in a file.
// Entries are stored as they came: an export loses nothing. GOOD keys in lower case are gcsim keys. Loaded before base.js and uses its pieces when called.

const PARTS = ['characters', 'weapons', 'artifacts'];
const NOTHING = {format: 'GOOD', version: 2, source: 'heimersin', characters: [], weapons: [], artifacts: []};
const readMine = () => { try { return {...structuredClone(NOTHING), ...JSON.parse(localStorage.getItem('mine'))}; } catch { return structuredClone(NOTHING); } };
let mine = readMine();
// changed in another tab: a save from this one must not undo it
addEventListener('storage', e => { if (e.key === 'mine' || e.key === null) mine = readMine(); });
const low = k => String(k ?? '').toLowerCase();
/** The Traveler's gear names no element, unlike the character. */
const wearer = k => low(k).replace(/^traveler.+/, 'traveler');
const mineCharacter = k => mine.characters.find(x => low(x.key) === teamKey(k));
const wornBy = (list, k) => mine[list].filter(x => x.location && wearer(x.location) === wearer(teamKey(k)));
const hasMine = () => PARTS.some(p => mine[p].length);

const GOOD_STAT = {hp: 'hp', hp_: 'hp%', atk: 'atk', atk_: 'atk%', def: 'def', def_: 'def%', eleMas: 'em', enerRech_: 'er', critRate_: 'cr', critDMG_: 'cd', heal_: 'heal', physical_dmg_: 'phys%', anemo_dmg_: 'anemo%', geo_dmg_: 'geo%', electro_dmg_: 'electro%', hydro_dmg_: 'hydro%', pyro_dmg_: 'pyro%', cryo_dmg_: 'cryo%', dendro_dmg_: 'dendro%'};
const SLOT = {flower: 'Flower', plume: 'Plume', sands: 'Sands', goblet: 'Goblet', circlet: 'Circlet'};
const CLASS = {sword: 'Swords', claymore: 'Claymores', polearm: 'Polearms', bow: 'Bows', catalyst: 'Catalysts'};

/** Read a GOOD file: {data, odd}, where `odd` are the keys this project does not know. Sections it lacks are absent. */
function readGood(text) {
  let v;
  try { v = JSON.parse(text); } catch { throw new Error(T('This is not a JSON file.')); }
  if (v?.format !== 'GOOD') throw new Error(T('This is not a GOOD file: export one from a scanner or Genshin Optimizer.'));
  const whole = (x, a, b, d) => Number.isFinite(+x) && x !== null ? Math.max(a, Math.min(b, Math.round(+x))) : d;
  const list = (part, f) => {
    if (v[part] === undefined) return;
    if (!Array.isArray(v[part])) throw new Error(T('The file is damaged: “{0}” is not a list.', part));
    v[part] = v[part].filter(x => x && typeof x === 'object' && !Array.isArray(x)).map(f);
  };
  list('characters', x => ({...x, key: String(x.key), level: whole(x.level, 1, 100, 1), constellation: whole(x.constellation, 0, 6, 0), talent: Object.fromEntries(['auto', 'skill', 'burst'].map(t => [t, whole(x.talent?.[t], 1, 15, 1)]))}));
  list('weapons', x => ({...x, key: String(x.key), level: whole(x.level, 1, 90, 1), refinement: whole(x.refinement, 1, 5, 1), location: String(x.location ?? '')}));
  list('artifacts', x => ({...x, setKey: String(x.setKey), slotKey: String(x.slotKey), mainStatKey: String(x.mainStatKey), level: whole(x.level, 0, 20, 0), rarity: whole(x.rarity, 1, 5, 5), location: String(x.location ?? ''),
    substats: (Array.isArray(x.substats) ? x.substats : []).filter(s => s && typeof s === 'object').map(s => ({...s, key: String(s.key ?? ''), value: +s.value || 0}))}));
  if (!PARTS.some(p => v[p]?.length)) throw new Error(T('The file has no characters, weapons or artifacts.'));
  const odd = new Set([...(v.characters || []).map(x => x.key).filter(k => !everyone[low(k)]), ...(v.weapons || []).map(x => x.key).filter(k => !arms[low(k)]), ...(v.artifacts || []).map(x => x.setKey).filter(k => !suits[low(k)])]);
  return {data: v, odd: [...odd]};
}
function keepMine(next) {
  try { localStorage.setItem('mine', JSON.stringify(next)); } catch { throw new Error(T('This browser has no space left for saved data')); }
  localStorage.setItem('mine:copy', 'old');
  mine = next;
  // ask the browser not to clear it when space runs low
  navigator.storage?.persist?.().catch(() => {});
}
const changeMine = async f => { try { const next = structuredClone(mine); f(next); keepMine(next); await route(); } catch (e) { say(e.message); } };

const counts = v => [v.characters && many(v.characters.length, 'character', 'characters'), v.weapons && many(v.weapons.length, 'weapon', 'weapons'), v.artifacts && many(v.artifacts.length, 'artifact', 'artifacts')].filter(Boolean).join(', ');
function importMine() {
  const box = h('div', {class: 'stack'}), input = h('input', {type: 'file', accept: '.json,application/json', 'aria-label': T('GOOD file'), onchange: async () => {
    const f = input.files[0];
    if (!f) return;
    try {
      const text = await f.text(), head = (() => { try { return JSON.parse(text); } catch { return null; } })();
      if (head?.format === BACKUP) return box.replaceChildren(...backupStep(head).filter(Boolean));
      const {data, odd} = readGood(text);
      box.replaceChildren(...[h('p', {}, h('b', {}, T('In the file: {0}.', counts(data)))),
        hasMine() && empty(T('It replaces what is saved now: {0}. Sections missing from the file stay.', counts(mine))),
        odd.length > 0 && empty(T('Not in the catalog yet, kept but not shown: {0}.', odd.slice(0, 12).join(', ') + (odd.length > 12 ? '…' : ''))),
        h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: guard(async () => { keepMine({...mine, ...data}); localStorage.removeItem('mine:copy'); shut(); say(T('Saved.')); await route(); })}, T('Save')))].filter(Boolean));
    } catch (e) { box.replaceChildren(h('div', {class: 'note'}, e.message)); }
  }});
  dialog(dialogHead(T('Import from the game')), h('h3', {}, T('From a file')),
    empty(T('Choose a GOOD file. Inventory scanners and Genshin Optimizer export this format. A backup of this site will do too.')), empty(T('The data stays in this browser and is not sent anywhere.')), input, box, site && showcaseForm());
}
/** Hand the user a file. */
function saveFile(text, name) {
  const a = h('a', {href: URL.createObjectURL(text instanceof Blob ? text : new Blob([text], {type: 'application/json'})), download: name});
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
function exportMine() {
  saveFile(JSON.stringify(mine), 'heimersin.good.json');
  localStorage.removeItem('mine:copy');
  route();
}
const range = (a, b, f = String) => Array.from({length: b - a + 1}, (_, i) => [a + i, f(a + i)]);
const picker = (label, list, now, on) => h('label', {}, h('span', {}, label), h('select', {onchange: e => on(e.target.value)}, list.map(([v, t]) => h('option', {value: v, selected: String(v) === String(now)}, t))));

/** The character who wears it; the Traveler without an element is any of theirs. */
const whose = x => wearer(x.location) === 'traveler' ? low(mine.characters.find(c => wearer(c.key) === 'traveler')?.key ?? 'traveleranemo') : low(x.location);
/** CRIT value: how CRIT Rate and CRIT DMG of the substats are usually added up. */
const critOf = x => x.substats.reduce((a, s) => a + (s.key === 'critRate_' ? 2 * s.value : s.key === 'critDMG_' ? s.value : 0), 0);

// ---------------------------------------------------------------------------------------------
// In a team

// Main stats of an artifact at +0 and at the highest level, by rarity from one star; they grow evenly in between.
const MAIN = {
  hp: [[129, 324], [258, 843], [430, 1893], [645, 3571], [717, 4780]], atk: [[8, 21], [17, 55], [28, 123], [42, 232], [47, 311]],
  hp_: [[3.1, 7.9], [4.2, 13.7], [5.2, 23.1], [6.3, 34.8], [7, 46.6]], def_: [[3.9, 9.9], [5.2, 17.1], [6.6, 28.8], [7.9, 43.5], [8.7, 58.3]],
  eleMas: [[12.6, 31.6], [16.8, 54.8], [21, 92.3], [25.2, 139.3], [28, 186.5]], enerRech_: [[3.5, 8.8], [4.7, 15.2], [5.8, 25.6], [7, 38.7], [7.8, 51.8]],
  critRate_: [[2.1, 5.3], [2.8, 9.1], [3.5, 15.4], [4.2, 23.2], [4.7, 31.1]], critDMG_: [[4.2, 10.5], [5.6, 18.3], [7, 30.8], [8.4, 46.4], [9.3, 62.2]],
  heal_: [[2.4, 6.1], [3.2, 10.5], [4, 17.8], [4.8, 26.8], [5.4, 35.9]],
};
const mainValue = x => {
  const [a, b] = (MAIN[x.mainStatKey] || MAIN[x.mainStatKey === 'physical_dmg_' ? 'def_' : 'hp_'])[x.rarity - 1];
  return a + (b - a) * Math.min(1, x.level / (4 * x.rarity));
};
/** Sums of the main stats and substats by the simulator's names, shares instead of percents. */
function sumOf(list) {
  const sum = {};
  const add = (k, v) => { const s = GOOD_STAT[k]; if (s && v) sum[s] = (sum[s] || 0) + (k.endsWith('_') ? v / 100 : v); };
  for (const x of list) { add(x.mainStatKey, mainValue(x)); for (const s of x.substats) add(s.key, s.value); }
  return Object.fromEntries(Object.entries(sum).map(([k, v]) => [k, +v.toFixed(5)]));
}
const CAPS = [20, 40, 50, 60, 70, 80, 90];
/** Level and its cap. Files made by hand may lack the ascension. */
const levelOf = x => [x.level, Math.max(x.level, CAPS[x.ascension] ?? CAPS.find(c => c >= x.level) ?? 90)];
/** Level 90 is not written, so that equal builds stay equal. */
const setLevel = (x, part, v) => { if (v + '' === '90,90') delete x[part]; else x[part] = v; };

/** The highest constellations the simulator plays, learned from its answers. They are kept for this visit only: the next
    version may play more. */
const readLimits = () => { try { return JSON.parse(sessionStorage.getItem('limits')) || {}; } catch { return {}; } };
const consOf = k => Math.min(mineCharacter(k).constellation, readLimits()[k] ?? 6);
function learnLimit(k, top) { try { sessionStorage.setItem('limits', JSON.stringify({...readLimits(), [k]: top})); } catch { /* the next fight will tell again */ } }

/** Does the character wear anything in the inventory? One who is only marked as owned has no build to count with. */
const geared = k => !!mineCharacter(k) && ['weapons', 'artifacts'].some(p => wornBy(p, k).length > 0);
/** Put the owned character's build into `x`, with the stats of the artifacts they wear. The names in the answer are what
    the simulator does not support: such a weapon stays as it was, such a set gives no bonus. `worn` and `w` are other owned
    things instead of the worn ones. */
function wearMine(x, worn = wornBy('artifacts', x.key), w = wornBy('weapons', x.key)[0]) {
  const left = {weapon: [], sets: []}, c = mineCharacter(x.key);
  if (c) { x.cons = consOf(x.key); x.talents = ['auto', 'skill', 'burst'].map(t => Math.min(10, c.talent[t])); setLevel(x, 'level', levelOf(c)); }
  if (w && pick[low(w.key)]?.class === pick[x.key].class) { Object.assign(x, {weapon: low(w.key), refine: w.refinement, params: structuredClone(pick[low(w.key)].params)}); setLevel(x, 'arm', levelOf(w)); }
  else if (w) left.weapon.push(weapon(low(w.key)).name);
  if (worn.length) left.sets = wearArtifacts(x, worn);
  return left;
}
const sameBuild = (a, b) => { const flatten = x => JSON.stringify(x, (_, v) => v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => a < b ? -1 : 1)) : v); return flatten(a) === flatten(b); };
/** How a build stands to what the character wears in the inventory: `same` is no difference, `gaps` are the reasons why
    the number is still not quite theirs. Without `gaps` it is another build. */
function besideMine(x) {
  const y = structuredClone(x), left = wearMine(y), c = mineCharacter(x.key).constellation, same = sameBuild(x, {...y, cons: x.cons}) && (x.cons === c || x.cons === y.cons);
  // the constellation alone may differ: a limit of the simulator is not known until a fight runs into it
  if (!same && !(x.cons < c && sameBuild(x, {...y, cons: x.cons}))) return {same};
  return {same, gaps: gapsOf(x, left, wornBy('weapons', x.key).length, wornBy('artifacts', x.key).length)};
}
/** Why the number of an owned character is not quite theirs: `left` is what the simulator does not support, `arm` and `pieces` tell if
    there is a weapon and artifacts at all. */
function gapsOf(x, left, arm, pieces) {
  const c = mineCharacter(x.key).constellation;
  return [x.cons < c && (x.cons === readLimits()[x.key] ? T('the simulator does not support C{0} yet, counted with C{1}', c, x.cons) : T('C{0} here, C{1} in the inventory', x.cons, c)),
    left.weapon.length > 0 && T('the simulator does not know {0} yet, counted with {1}', left.weapon[0], weapon(x.weapon).name), left.sets.length > 0 && T('no set bonus yet: {0}', left.sets.join(', ')),
    !arm && T('no weapon in the inventory, counted with {0}', weapon(x.weapon).name), !pieces && T('no artifacts in the inventory, counted with standard ones')].filter(Boolean);
}
function wearArtifacts(x, worn) {
  // the standard build beside them gets the same main stats
  for (const s of ['sands', 'goblet', 'circlet']) { const k = GOOD_STAT[worn.find(a => a.slotKey === s)?.mainStatKey]; if (meta[s].includes(k)) x[s] = k; }
  x.free = x.free.map((r, i) => Math.min(r, room(x, i)));
  for (const s of ['cr', 'cd', 'atk%', 'er', 'em', 'hp%', 'def%']) { const i = meta.subs.indexOf(s), left = ROLLS - x.free.reduce((a, b) => a + b); if (left > 0) x.free[i] += Math.min(left, room(x, i) - x.free[i]); }
  x.own = sumOf(worn);
  const n = {};
  for (const a of worn) n[low(a.setKey)] = (n[low(a.setKey)] || 0) + 1;
  const full = Object.entries(n).filter(([, n]) => n > 1), known = k => meta.sets.some(s => s.key === k);
  x.sets = full.filter(([k]) => known(k)).map(([key, n]) => ({key, count: n > 3 ? 4 : 2}));
  return full.filter(([k]) => !known(k)).map(([k]) => setName(k));
}
/** The stats of real artifacts: [[name, value]] in the usual order. */
const ownStats = own => Object.keys(STAT).filter(k => own[k]).map(k => [stat(k).replace(/%$/, ''), FLAT.includes(k) ? '+' + int(own[k]) : '+' + point((own[k] * 100).toFixed(1)) + (lang === 'ru' ? '\u00a0%' : '%')]);
