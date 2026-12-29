'use strict';
// The characters a player shows in the game, by UID: what they wear is added to the inventory of this browser. The answer comes
// through crates/web/server.js, so this is on the site only (docs/site.md). Loaded before base.js and uses its pieces when called.

const PROPS = {HP: 'hp', HP_PERCENT: 'hp_', ATTACK: 'atk', ATTACK_PERCENT: 'atk_', DEFENSE: 'def', DEFENSE_PERCENT: 'def_', ELEMENT_MASTERY: 'eleMas', CHARGE_EFFICIENCY: 'enerRech_', CRITICAL: 'critRate_', CRITICAL_HURT: 'critDMG_', HEAL_ADD: 'heal_',
  PHYSICAL_ADD_HURT: 'physical_dmg_', WIND_ADD_HURT: 'anemo_dmg_', ROCK_ADD_HURT: 'geo_dmg_', ELEC_ADD_HURT: 'electro_dmg_', WATER_ADD_HURT: 'hydro_dmg_', FIRE_ADD_HURT: 'pyro_dmg_', ICE_ADD_HURT: 'cryo_dmg_', GRASS_ADD_HURT: 'dendro_dmg_'};
const EQUIPS = {EQUIP_BRACER: 'flower', EQUIP_NECKLACE: 'plume', EQUIP_SHOES: 'sands', EQUIP_RING: 'goblet', EQUIP_DRESS: 'circlet'};
const propKey = s => PROPS[String(s).replace('FIGHT_PROP_', '')];

/** The showcase in the words of a GOOD file: {list: [{key, character, weapon, artifacts}], odd}, `odd` is how many are unknown. */
function readShowcase(v) {
  const list = [], byId = new Map(Object.values(arms).map(x => [String(x.id), x]));
  let odd = 0;
  for (const a of v?.avatarInfoList || []) {
    const id = AVATARS[a.avatarId] || AVATARS[`${a.avatarId}-${a.skillDepotId}`], [key, ...talents] = id || [];
    if (!everyone[key]) { odd++; continue; }
    const prop = n => +(a.propMap?.[n]?.val ?? 0), location = mineCharacter(key) || wearer(key) === 'traveler' ? goodName(key) : newCharacter(key).key, one = {key, artifacts: [], character: {key: newCharacter(key).key, level: prop(4001) || 1, ascension: prop(1002), constellation: Math.min(6, a.talentIdList?.length || 0),
      talent: Object.fromEntries(['auto', 'skill', 'burst'].map((t, n) => [t, a.skillLevelMap?.[talents[n]] || 1]))}};
    for (const e of a.equipList || []) {
      if (e.weapon) {
        const w = byId.get(String(e.itemId));
        if (w) one.weapon = {key: goodKey(w.en), level: e.weapon.level || 1, ascension: e.weapon.promoteLevel || 0, refinement: 1 + (Object.values(e.weapon.affixMap || {})[0] || 0), location, lock: true}; else odd++;
      } else if (e.reliquary) {
        const f = e.flat || {}, suit = suits[RELICS[f.setId]], slotKey = EQUIPS[f.equipType], mainStatKey = propKey(f.reliquaryMainstat?.mainPropId);
        if (suit && slotKey && mainStatKey) one.artifacts.push({setKey: goodKey(suit.en), slotKey, level: Math.max(0, (e.reliquary.level || 1) - 1), rarity: f.rankLevel || 5, mainStatKey, location, lock: true, substats: (f.reliquarySubstats || []).map(s => ({key: propKey(s.appendPropId), value: +s.statValue})).filter(s => s.key)}); else odd++;
      }
    }
    list.push(one);
  }
  return {list, odd};
}
/** Put the showcase into the inventory `m`. A piece that is there already, maybe at a lower level, is updated, not repeated. */
function addShowcase(m, list) {
  const used = new Set(), here = (x, who) => !!x.location && wearer(x.location) === wearer(who);
  /** The best of the same: worn by this character, then the closest to what is shown. */
  const find = (part, who, same) => m[part].filter(y => !used.has(y) && same(y)).sort((a, b) => here(b, who) - here(a, who) || b.level - a.level)[0];
  const put = (part, who, x, old, slot) => {
    for (const y of m[part]) if (y !== old && here(y, who) && slot(y)) y.location = '';
    if (old) Object.assign(old, x, {lock: old.lock}); else m[part].push(old = x);
    used.add(old);
  };
  for (const {character, weapon, artifacts} of structuredClone(list)) {
    // the twins and the elements of the Traveler are one character with their own talents
    const old = m.characters.find(c => low(c.key) === low(character.key));
    if (old) Object.assign(old, character); else m.characters.push(character);
    if (weapon) put('weapons', weapon.location, weapon, find('weapons', weapon.location, y => low(y.key) === low(weapon.key) && y.level <= weapon.level && y.refinement <= weapon.refinement), () => true);
    for (const x of artifacts) {
      const value = new Map(x.substats.map(s => [s.key, s.value]));
      put('artifacts', x.location, x, find('artifacts', x.location, y => low(y.setKey) === low(x.setKey) && y.slotKey === x.slotKey && y.mainStatKey === x.mainStatKey && y.rarity === x.rarity && y.level <= x.level && y.substats.filter(s => s.key).length > 2 && y.substats.every(s => !s.key || s.value <= (value.get(s.key) ?? -1) + .11)), y => y.slotKey === x.slotKey);
    }
  }
}

const ENKA_SAYS = {wrong_uid: 'There is no such UID: it has 9 or 10 digits.', not_found: 'There is no such player.', profile_unavailable: 'The game does not give out this profile.', maintenance: 'The game is under maintenance, or Enka is not ready for the new version yet.', upstream_busy: 'Too many requests now. Try again in a minute.'};
async function askShowcase(uid) {
  let r, v;
  try { r = await fetch('/enka/' + uid); v = await r.json(); } catch { throw new Error(T('Enka did not answer. Try again later.')); }
  if (!r.ok) throw new Error(T(ENKA_SAYS[v.code] || 'Enka did not answer. Try again later.'));
  return v;
}
/** The part of the import window that asks by UID. */
function showcaseForm() {
  const box = h('div', {class: 'stack'}), input = h('input', {id: 'uid', inputmode: 'numeric', autocomplete: 'off', maxlength: 10, placeholder: 'UID', 'aria-label': 'UID', value: localStorage.getItem('uid') || ''}), go = h('button', {}, icon('search'), T('Show characters'));
  const form = h('form', {class: 'row', onsubmit: async e => {
    e.preventDefault();
    const uid = input.value.trim();
    if (!/^\d{9,10}$/.test(uid)) return box.replaceChildren(h('div', {class: 'note'}, T(ENKA_SAYS.wrong_uid)));
    go.disabled = true;
    box.replaceChildren(empty(T('Asking…')));
    try {
      const {list, odd} = readShowcase(await askShowcase(uid)), on = new Set(list);
      localStorage.setItem('uid', uid);
      if (!list.length) return box.replaceChildren(h('div', {class: 'note calm'}, T('No characters are shown. In the game open your profile, put characters on display and allow their details to be seen. It takes a few minutes to appear.')));
      const add = h('button', {type: 'button', class: 'main', onclick: () => { const some = list.filter(x => on.has(x)); shut(); putMine(m => { for (const p of PARTS) m[p] ||= []; addShowcase(m, some); }, route, T('Added from the game: {0}', many(some.length, 'character', 'characters'))); }}, T('Add to mine'));
      box.replaceChildren(...[h('div', {class: 'shown'}, list.map(x => h('button', {type: 'button', class: 'shown-character', 'aria-pressed': 'true', style: tint(x.key), onclick: e => { if (!on.delete(x)) on.add(x); e.currentTarget.setAttribute('aria-pressed', String(on.has(x))); add.disabled = !on.size; }},
        face(x.key, 'round'), h('span', {class: 'cut'}, h('b', {}, character(x.key).name), h('span', {class: 'dim small'}, `${x.character.level} · C${x.character.constellation} · ${Object.values(x.character.talent).join('/')}`))))),
        empty(T('Their weapons and artifacts are added too. What you have already is updated, nothing else changes.')), odd > 0 && empty(T('Not in the catalog yet and left out: {0}', odd)), h('div', {class: 'row'}, add)].filter(Boolean));
    } catch (err) { box.replaceChildren(h('div', {class: 'note'}, err.message)); } finally { go.disabled = false; }
  }}, input, go);
  return h('section', {class: 'stack'}, h('h3', {}, T('By UID')), empty(T('The characters on display in your game profile, up to twelve. The UID goes to Enka.Network through this site; the site keeps nothing.')), form, box);
}
