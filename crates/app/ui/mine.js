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
const mineHero = k => mine.characters.find(x => low(x.key) === inSquad(k));
const wornBy = (list, k) => mine[list].filter(x => x.location && wearer(x.location) === wearer(inSquad(k)));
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
      const {data, odd} = readGood(await f.text());
      box.replaceChildren(...[h('p', {}, h('b', {}, T('In the file: {0}.', counts(data)))),
        hasMine() && empty(T('It replaces what is saved now: {0}. Sections missing from the file stay.', counts(mine))),
        odd.length > 0 && empty(T('Not in the catalog yet, kept but not shown: {0}.', odd.slice(0, 12).join(', ') + (odd.length > 12 ? '…' : ''))),
        h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: guard(async () => { keepMine({...mine, ...data}); localStorage.removeItem('mine:copy'); shut(); say(T('Saved.')); await route(); })}, T('Save')))].filter(Boolean));
    } catch (e) { box.replaceChildren(h('div', {class: 'note'}, e.message)); }
  }});
  dialog(h('div', {class: 'row spread'}, h('h2', {}, T('Import from the game')), h('button', {type: 'button', onclick: shut}, T('Close'))),
    empty(T('Choose a GOOD file. Inventory scanners and Genshin Optimizer export this format.')), empty(T('The data stays in this browser and is not sent anywhere.')), input, box);
}
function exportMine() {
  const a = h('a', {href: URL.createObjectURL(new Blob([JSON.stringify(mine)], {type: 'application/json'})), download: 'heimersin.good.json'});
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  localStorage.removeItem('mine:copy');
  route();
}
/** The line above every list of own things. */
const mineBar = () => h('div', {class: 'shared own'}, h('span', {}, hasMine() ? [h('b', {}, T('Yours: ')), counts(mine), localStorage.getItem('mine:copy') && h('span', {class: 'dim small', style: 'display:block'}, T('Kept in this browser only. There are changes since the last file: export a copy.'))] : T('Nothing of yours is here yet. Import it from the game or mark things by hand; the Base works without it.')),
  h('div', {class: 'row'}, h('button', {onclick: importMine}, T('Import')), hasMine() && h('button', {onclick: exportMine}, T('Export'))));

/** Own things only, or everything. One choice for the lists of characters and weapons. */
let onlyMine = false;
const mineSwitch = redraw => {
  const b = [[T('All'), false], [T('Mine'), true]].map(([n, v]) => h('button', {'aria-pressed': String(onlyMine === v), onclick: () => { onlyMine = v; b.forEach((x, i) => x.setAttribute('aria-pressed', String(!!i === v))); redraw(); }}, n));
  return h('div', {class: 'seg', role: 'group', 'aria-label': T('Show')}, b);
};
const range = (a, b, f = String) => Array.from({length: b - a + 1}, (_, i) => [a + i, f(a + i)]);
const picker = (label, list, now, on) => h('label', {}, h('span', {}, label), h('select', {onchange: e => on(e.target.value)}, list.map(([v, t]) => h('option', {value: v, selected: String(v) === String(now)}, t))));

/** Mark a character by hand. */
function ownHero(k) {
  const was = mineHero(k), x = was ? structuredClone(was) : {key: hero(k).en.replace(/[^A-Za-z0-9 ]/g, '').split(' ').map(w => w && w[0].toUpperCase() + w.slice(1)).join('').replace(/^Traveler.*/, 'Traveler' + (ELEMENT[hero(k).element] || '')), level: 90, ascension: 6, constellation: 0, talent: {auto: 1, skill: 1, burst: 1}};
  const put = f => { shut(); changeMine(m => { m.characters = m.characters.filter(y => low(y.key) !== low(x.key)); if (f) m.characters.push(x); }); };
  dialog(h('div', {class: 'row spread'}, h('h2', {}, hero(k).name), h('button', {type: 'button', onclick: shut}, T('Close'))),
    h('div', {class: 'fields two'}, picker(T('Constellation'), range(0, 6, n => T('C{0}', n)), x.constellation, v => { x.constellation = +v; }), [['auto', 'Normal attacks'], ['skill', 'Skill'], ['burst', 'Burst']].map(([t, n]) => picker(T('{0}, level', T(n)), range(1, 10), Math.min(10, x.talent[t]), v => { x.talent[t] = +v; }))),
    empty(T('Talent levels without the constellation bonus.')),
    h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: () => put(true)}, was ? T('Save') : T('I have this character')), was && h('button', {type: 'button', onclick: () => put(false)}, T('Not mine'))));
}

// ---------------------------------------------------------------------------------------------
// Weapons

function pageArms() {
  let kind = '';
  const box = h('div', {class: 'people'}), all = Object.values(arms).filter(w => w.rarity > 2 || mine.weapons.some(x => low(x.key) === w.key)).sort((a, b) => b.rarity - a.rarity || a.name.localeCompare(b.name, lang));
  const card = w => {
    const v = mine.weapons.filter(x => low(x.key) === w.key).sort((a, b) => b.refinement - a.refinement || b.level - a.level);
    return h('button', {class: 'card thing' + (v.length ? ' have' : ''), onclick: () => ownArm(w.key)}, arm(w.key), h('span', {}, h('b', {}, w.name), h('span', {class: 'dim small'}, `${w.rarity}★`, !pick[w.key] && ', ' + T('not in the simulator yet')),
      v.length > 0 && h('span', {class: 'small has'}, v.slice(0, 4).map(x => `R${x.refinement}` + (x.location ? ` ${hero(whose(x)).name}` : '')).join(', ') + (v.length > 4 ? '…' : ''))));
  };
  const fill = () => {
    const w = input.value.trim().toLowerCase(), own = new Set(mine.weapons.map(x => low(x.key)));
    const list = all.filter(x => (!kind || x.class === kind) && (!onlyMine || own.has(x.key)) && words(x).toLowerCase().includes(w));
    box.replaceChildren(...list.map(card));
    if (!list.length) box.append(empty(T('Nothing found.')));
  };
  const input = h('input', {type: 'search', placeholder: T('Weapon name'), 'aria-label': T('Weapon name'), oninput: fill});
  const kinds = Object.entries(CLASS).map(([k, n]) => h('button', {'aria-pressed': 'false', class: 'elem', style: '--c:var(--ink)', onclick: e => { kind = kind === k ? '' : k; for (const b of kinds) b.setAttribute('aria-pressed', String(b === e.currentTarget && !!kind)); fill(); }}, T(n)));
  fill();
  return [h('h1', {}, T('Weapons')), mineBar(), h('div', {class: 'row'}, mineSwitch(fill), input, kinds), box];
}
/** The character who wears it; the Traveler without an element is any of theirs. */
const whose = x => wearer(x.location) === 'traveler' ? low(mine.characters.find(c => wearer(c.key) === 'traveler')?.key ?? 'traveleranemo') : low(x.location);
function ownArm(k) {
  const v = structuredClone(mine.weapons.filter(x => low(x.key) === k)), box = h('div', {class: 'stack'});
  const draw = () => box.replaceChildren(...v.length ? v.map((x, i) => h('div', {class: 'row spread copy'}, h('span', {}, T('Level {0}', x.level), x.location && h('span', {class: 'dim'}, ', ' + hero(whose(x)).name)), h('div', {class: 'row'}, picker(T('Refinement'), range(1, 5, n => 'R' + n), x.refinement, n => { x.refinement = +n; }), h('button', {type: 'button', onclick: () => { v.splice(i, 1); draw(); }}, T('Remove'))))) : [empty(T('You have none of these.'))]);
  draw();
  const key = arms[k].en.replace(/[^A-Za-z0-9 -]/g, '').split(/[ -]/).map(w => w && w[0].toUpperCase() + w.slice(1)).join('');
  dialog(h('div', {class: 'row spread'}, h('h2', {}, arms[k].name), h('button', {type: 'button', onclick: shut}, T('Close'))), box,
    h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: () => { shut(); changeMine(m => { m.weapons = [...m.weapons.filter(x => low(x.key) !== k), ...v]; }); }}, T('Save')), h('button', {type: 'button', onclick: () => { v.push({key, level: 90, ascension: 6, refinement: 1, location: '', lock: false}); draw(); }}, T('Add a copy'))));
}

// ---------------------------------------------------------------------------------------------
// Artifacts

const statText = (k, v) => `${stat(GOOD_STAT[k]) ? stat(GOOD_STAT[k]).replace(/%$/, '') : k} ${k.endsWith('_') ? '+' + point(v.toFixed(1)) + (lang === 'ru' ? '\u00a0%' : '%') : '+' + int(v)}`;
/** CRIT value: how CRIT Rate and CRIT DMG of the substats are usually added up. */
const critOf = x => x.substats.reduce((a, s) => a + (s.key === 'critRate_' ? 2 * s.value : s.key === 'critDMG_' ? s.value : 0), 0);
const sift = {set: '', slot: '', main: '', sort: 'crit'}; // the last choices
function pageArtifacts() {
  if (!mine.artifacts.length) return [h('h1', {}, T('Artifacts')), mineBar(), h('section', {class: 'card none'}, h('h2', {}, T('No artifacts yet')), empty(T('Import a GOOD file with your inventory. Teams use standard artifacts until then.')), h('div', {class: 'row'}, h('button', {class: 'main', onclick: importMine}, T('Import'))))];
  const box = h('div', {class: 'pieces'}), more = h('button', {onclick: () => { shownN += 120; fill(false); }}), head = h('span', {class: 'dim'});
  let shownN = 120;
  const label = k => suits[low(k)]?.name || k;
  const piece = x => h('section', {class: 'card piece'}, h('div', {class: 'row spread'}, h('b', {}, label(x.setKey)), h('span', {class: 'num'}, '+' + x.level)),
    h('div', {class: 'row spread small'}, h('span', {}, T(SLOT[x.slotKey] || x.slotKey), ', ', stat(GOOD_STAT[x.mainStatKey]) || x.mainStatKey), h('span', {class: 'dim'}, `${x.rarity}★`)),
    h('div', {class: 'small dim subs2'}, x.substats.filter(s => s.key).map(s => h('span', {}, statText(s.key, s.value)))),
    h('div', {class: 'row spread small'}, x.location ? h('span', {class: 'row wears'}, face(whose(x), 'round'), hero(whose(x)).name) : h('span', {class: 'dim'}, T('not equipped')), h('span', {class: 'dim num', title: T('CRIT value: twice CRIT Rate plus CRIT DMG')}, 'CV ' + point(critOf(x).toFixed(1)))));
  const fill = (again = true) => {
    if (again) shownN = 120;
    const list = mine.artifacts.filter(x => (!sift.set || low(x.setKey) === sift.set) && (!sift.slot || x.slotKey === sift.slot) && (!sift.main || x.mainStatKey === sift.main));
    list.sort((a, b) => sift.sort === 'crit' ? critOf(b) - critOf(a) : b.level - a.level || critOf(b) - critOf(a));
    head.textContent = T('{0} of {1}', list.length, mine.artifacts.length);
    box.replaceChildren(...list.slice(0, shownN).map(piece));
    if (!list.length) box.append(empty(T('Nothing found.')));
    more.hidden = list.length <= shownN;
    more.textContent = T('Show {0} more', Math.min(120, list.length - shownN));
  };
  const some = (f, name) => [...new Set(mine.artifacts.map(f))].map(k => [k, name(k)]).sort((a, b) => a[1].localeCompare(b[1], lang)), any = ['', T('any')];
  const choice = (key, name, list) => { if (!list.some(x => x[0] === sift[key])) sift[key] = list[0][0]; return picker(name, list, sift[key], v => { sift[key] = v; fill(); }); };
  const filters = [choice('set', T('Set'), [any, ...some(x => low(x.setKey), label)]), choice('slot', T('Slot'), [any, ...Object.entries(SLOT).map(([k, n]) => [k, T(n)])]), choice('main', T('Main stat'), [any, ...some(x => x.mainStatKey, k => stat(GOOD_STAT[k]) || k)]), choice('sort', T('Sort by'), [['crit', T('CRIT value')], ['level', T('level')]])];
  fill();
  return [h('div', {class: 'row spread'}, h('h1', {}, T('Artifacts')), head), mineBar(), h('div', {class: 'row strip'}, filters), box, h('div', {}, more)];
}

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

/** Put the owned character's build into `x`, with the stats of the artifacts they wear. The names in the answer are what
    the simulator does not support: such a weapon stays as it was, such a set gives no bonus. */
function wearMine(x) {
  const left = {weapon: [], sets: []}, c = mineHero(x.key), worn = wornBy('artifacts', x.key), w = wornBy('weapons', x.key)[0];
  if (c) { x.cons = c.constellation; x.talents = ['auto', 'skill', 'burst'].map(t => Math.min(10, c.talent[t])); setLevel(x, 'level', levelOf(c)); }
  if (w && pick[low(w.key)]?.class === pick[x.key].class) { Object.assign(x, {weapon: low(w.key), refine: w.refinement, params: structuredClone(pick[low(w.key)].params)}); setLevel(x, 'arm', levelOf(w)); }
  else if (w) left.weapon.push(weapon(low(w.key)).name);
  if (worn.length) left.sets = wearArtifacts(x, worn);
  return left;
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
