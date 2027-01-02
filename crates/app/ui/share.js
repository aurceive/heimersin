'use strict';
// Teams as text: a link, a file or a gcsim config, both ways, after Stellar Optimizer (docs/interface.md). A link carries the
// team in the part of the address after #, which browsers do not send to any server. What comes in is somebody else's, so only
// known fields with sane values are taken from it. Loaded before base.js and uses its pieces when called.

const TEAM_FILE = 'heimersin-team', LINK = '#take/';
const inflated = 200_000; // characters; a real team takes two or three thousand

async function pump(data, stream) {
  const out = [], reader = new Blob([data]).stream().pipeThrough(stream).getReader();
  for (let n = 0;;) {
    const {done, value} = await reader.read();
    if (done) return new Uint8Array(await new Blob(out).arrayBuffer());
    if ((n += value.length) > inflated) { reader.cancel(); throw new Error(); }
    out.push(value);
  }
}
/** What a team is made of, without its tie to this inventory, which nobody else has. Rotations go as they are on the screen. */
const parcel = x => { const {rotations, ...m} = bareModel(current(x).model); return {format: TEAM_FILE, version: 1, name: x.name, lag: x.rating?.lag, model: {...m, ...rotations?.length > 1 && {rotations: rotations.map(({name, rounds}) => ({name, ...rounds && {rounds}}))}}}; };
async function linkOf(x) {
  const v = await pump(JSON.stringify(parcel(x)), new CompressionStream('deflate-raw'));
  return location.href.split('#')[0] + LINK + btoa(String.fromCharCode(...v)).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
}
async function unlink(code) {
  try {
    const v = Uint8Array.from(atob(code.replaceAll('-', '+').replaceAll('_', '/')), c => c.charCodeAt(0));
    return new TextDecoder().decode(await pump(v, new DecompressionStream('deflate-raw')));
  } catch { throw new Error(T('The link is damaged: copy it again in full.')); }
}

/** A model out of anything: unknown characters are an error, unknown details are dropped. */
function cleanModel(m) {
  const whole = (x, a, b, d) => Number.isInteger(x) && x >= a && x <= b ? x : d, one = (x, list, d) => list.includes(x) ? x : d;
  const level = x => Array.isArray(x) && Number.isInteger(x[0]) && Number.isInteger(x[1]) && x[0] >= 1 && x[0] <= x[1] && x[1] <= 100 ? [x[0], x[1]] : [90, 90];
  if (!Array.isArray(m?.characters) || !m.characters.length || m.characters.length > SLOTS || !Array.isArray(m.rounds)) throw new Error(T('There is no team in it.'));
  const characters = m.characters.map(x => {
    if (!pick[x?.key]) throw new Error(T('This version does not know the character {0}.', String(x?.key).slice(0, 40)));
    const cls = pick[x.key].class, arm = pick[x.weapon]?.class === cls && meta.weapons.some(w => w.key === x.weapon) ? x.weapon : meta.weapons.find(w => w.class === cls).key;
    const free = Array.isArray(x.free) && x.free.length === meta.subs.length ? x.free.map(n => whole(n, 0, 10, 0)) : Array(meta.subs.length).fill(0);
    const y = {key: x.key, cons: whole(x.cons, 0, 6, 0), talents: [0, 1, 2].map(i => whole(x.talents?.[i], 1, 15, 10)), weapon: arm, refine: whole(x.refine, 1, 5, 1),
      params: Object.fromEntries(Object.entries(arm === x.weapon && x.params || {}).filter(([k, n]) => /^\w{1,40}$/.test(k) && Number.isInteger(n))),
      sets: (Array.isArray(x.sets) ? x.sets : []).filter(p => meta.sets.some(s => s.key === p?.key)).slice(0, 2).map(p => ({key: p.key, count: whole(p.count, 1, 5, 2)})),
      sands: one(x.sands, meta.sands, 'atk%'), goblet: one(x.goblet, meta.goblet, 'atk%'), circlet: one(x.circlet, meta.circlet, 'cr'), free};
    setLevel(y, 'level', level(x.level));
    setLevel(y, 'arm', level(x.arm));
    if (x.own && typeof x.own === 'object') y.own = Object.fromEntries(Object.entries(x.own).filter(([k, n]) => GOOD_OF[k] && Number.isFinite(n) && Math.abs(n) < 1e5));
    const off = meta.upgrades.filter(u => u.characters.includes(x.key) && Array.isArray(x.off) && x.off.includes(u.key)).map(u => u.key);
    if (off.length) y.off = off;
    return y;
  });
  if (new Set(characters.map(x => x.key)).size < characters.length) throw new Error(T('A character is in this team twice.'));
  const clean = v => v.slice(0, 6).map(c => String(c).slice(0, 5000)), some = (Array.isArray(m.rotations) ? m.rotations : []).filter(r => r && typeof r === 'object').slice(0, MOST_ROTATIONS).map(r => ({name: String(r.name ?? '').slice(0, 60), ...Array.isArray(r.rounds) && {rounds: clean(r.rounds)}, ...Array.isArray(r.saved) && {saved: clean(r.saved)}, ...typeof r.id === 'string' && /^\w{1,30}$/.test(r.id) && {id: r.id}}));
  // exactly one of them is the chosen one, and no two are the same one
  const rotations = some.filter(r => !r.rounds).length === 1 && new Set(some.map((r, i) => r.id || 'r' + i)).size === some.length && {rotations: some};
  return {characters, rounds: clean(m.rounds), ...rotations, dry: m.dry === true, ...m.hp === true && {hp: true}, ...typeof m.game === 'string' && /^\d+\.\d+( v\d+)?$/.test(m.game) && {game: m.game}};
}
/** A team out of a rotation in the short notation: the characters it names, in the gear they join a team with. Nothing if the text is something else. */
async function teamOfStellar(text) {
  if (notStellar(text)) return;
  const keys = [...new Set(textsIn(text).flatMap(x => inkOf(x, meta.characters.map(y => y.key))).filter(x => x.kind === 'name').map(x => x.who))], {rounds, notes} = readRounds(text, keys);
  if (!rounds.some(c => turnsIn(treeOf(c) || []).some(x => x.acts.length))) return;
  if (keys.length > SLOTS) throw new Error(T('A team has up to four characters, and this rotation names more: {0}.', teamNames(keys)));
  const characters = await Promise.all(keys.map(async k => { const x = await gearFor(k); if (geared(k)) wearMine(x); return x; }));
  return {name: '', lag: null, told: notes, model: pack({characters, rounds, dry: false})};
}
/** A link, the text of a file or a gcsim config: {name, lag, model}. With a team `into`, a rotation in the short notation too. */
async function readTeam(text, into) {
  text = text.trim();
  const keys = into?.characters.map(x => x.key);
  if (keys?.length && looksStellar(text, keys)) { const {rounds, notes} = readRounds(text, keys); return {name: '', lag: null, notes, model: {...pack(into), rounds}}; }
  const code = text.match(/#take\/([\w-]+)/)?.[1];
  if (code) text = await unlink(code);
  if (!text || text.endsWith(LINK)) throw new Error(T('There is no team in it.'));
  if (!code) { const team = await teamOfStellar(text); if (team) return team; }
  if (!/^\{/.test(text) && !/\bchar\b/.test(text)) throw new Error(T('This is neither a team nor a rotation: no character of the game with an action was found in it.'));
  if (!text.startsWith('{')) return {name: '', lag: null, model: cleanModel(await call('/api/parse', {text}))};
  let v;
  try { v = modern(JSON.parse(text)); } catch { throw new Error(T('This is not a JSON file.')); }
  if (v?.format !== TEAM_FILE) throw new Error(T('This is not a team of this site.'));
  return {name: String(v.name ?? '').slice(0, 120), lag: LAGS.find(l => l + '' === v.lag + '') || null, model: cleanModel(v.model)};
}

/** The ways to hand a team over. `x` is a variant from My teams. */
const shareItems = x => [
  {icon: 'link', text: T('Copy a link to the team'), on: guard(async () => { await navigator.clipboard.writeText(await linkOf(x)); say(T('The link is copied. The whole team is inside it.')); })},
  {icon: 'upload', text: T('Save as a file'), on: () => saveFile(JSON.stringify(parcel(x), null, 1), x.name.replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-|-$/g, '') + '.team.json')},
  ...finished(x) ? [{icon: 'copy', text: T('Copy the rotation in the short notation'), on: () => { const m = unpack(x.model); copyRotation(m.rounds, m.characters.map(y => y.key)); }}, {icon: 'copy', text: T('Copy for Stellar'), on: () => { const m = unpack(x.model); copyForStellar(m.rounds, m.characters.map(y => y.key)); }}, {icon: 'copy', text: T('Copy the gcsim config'), on: guard(() => copyText(x.model))}] : []];

/** The window that takes a team in any of the three forms, or a rotation for the team `into`. `on` gets it. */
function takeDialog(title, note, on, into) {
  const forms = T('Rotation, link, team file or gcsim config');
  const area = h('textarea', {rows: 9, spellcheck: 'false', 'aria-label': forms, placeholder: forms}), take = guard(async text => { const v = await readTeam(text, into); shut(); await on(v); });
  const file = h('input', {type: 'file', accept: '.json,.txt,application/json,text/plain', 'aria-label': T('Team file'), onchange: guard(async () => { if (file.files[0]) await take(await file.files[0].text()); })});
  area.addEventListener('dragover', e => e.preventDefault());
  area.addEventListener('drop', guard(async e => { const f = e.dataTransfer.files[0]; if (f) { e.preventDefault(); await take(await f.text()); } }));
  dialog(dialogHead(title), empty(note), area, h('div', {class: 'row spread'}, h('button', {type: 'button', class: 'main', onclick: () => take(area.value)}, icon('download'), T('Import')), file));
  area.focus();
}
const keepTeam = async (v, name) => {
  const {id} = await call('/api/save', {id: null, name, model: v.model, rating: null});
  await loadOwn();
  go(deskLink(id));
  if (v.told?.length) say(v.told.join('. '));
};
const importTeam = () => takeDialog(T('Import a team'), T('Paste a rotation in the short notation, a link to a team, the text of a team file or a gcsim config, or choose a file. A rotation makes a team of the characters it names.'), v => keepTeam(v, v.name || character(v.model.characters[0].key).name));

/** A team from a link is shown first and kept only when asked, so that opening the link twice makes no copies. */
async function pageTake(code) {
  const v = await readTeam(LINK + code), name = v.name || teamNames(v.model.characters.map(x => x.key)), keys = v.model.characters.map(x => x.key);
  return [pageHead(name, null, act('plus', T('Copy to My teams'), guard(() => keepTeam(v, name)), 'main')), h('p', {class: 'dim'}, T('Somebody has shared this team with you. Its damage appears once it is in My teams.')), members(v.model.characters, x => ({href: characterHref(x.key), armLink: true})), h('div', {class: 'row'}, resonanceLine(keys, true)),
    ...(v.model.rotations || [{name: T('Rotation')}]).map(r => ({name: r.name, rounds: r.rounds || v.model.rounds})).filter(r => r.rounds.some(Boolean)).flatMap((r, i) => { const m = unpack({characters: v.model.characters, rounds: r.rounds}); return [h('div', {class: 'row spread'}, h('h2', {}, r.name), !i && looksBar(route)), h('div', {class: 'rounds'}, sameRounds(m.rounds).map(g => readRound(m, g, characterHref)))]; })];
}

// ---------------------------------------------------------------------------------------------
// Everything of the user in one file

const BACKUP = 'heimersin-backup';
function backUp() {
  const n = notes();
  saveFile(JSON.stringify({format: BACKUP, version: 1, made: new Date().toISOString(), inventory: mine, favorites: [...favs], builds: savedBuilds(), teams: own.map(x => ({...parcel(x), model: x.model, rating: x.rating, note: n[x.id]}))}), `heimersin-${new Date().toISOString().slice(0, 10)}.backup.json`);
  localStorage.removeItem('mine:copy');
  drawFrame();
}
/** The tie to the inventory, which only a backup of one's own brings. */
function tieBack(model, from) {
  const word = s => typeof s === 'string' && s.length < 300;
  return {...model, characters: model.characters.map((x, i) => {
    const {linked, picked: p} = from.characters[i], picked = {...word(p?.weapon) && {weapon: p.weapon}, ...Array.isArray(p?.artifacts) && {artifacts: p.artifacts.filter(word).slice(0, 5)}};
    return {...x, ...typeof linked === 'boolean' && {linked}, ...linked === true && Object.keys(picked).length && {picked}};
  })};
}
/** What a backup would bring: {inventory, builds, teams, favorites}. Teams and builds that are here already are left out. */
function readBackup(raw) {
  const v = modern(raw);
  const teams = [], builds = [], have = new Set(own.map(x => x.name + flat(bareModel(x.model)))), kept = savedBuilds(), old = new Set(kept.map(b => b.character + b.name + buildKey(b.gear)));
  let bad = 0;
  for (const x of Array.isArray(v.teams) ? v.teams : []) try {
    const model = cleanModel(x.model), name = String(x.name || T('New team')).slice(0, 120), r = x.rating;
    if (!have.has(name + flat(model))) teams.push({name, model: tieBack(model, x.model), note: String(x.note || '').slice(0, 500), rating: r && [r.mean, r.se].every(Number.isFinite) && LAGS.some(l => l + '' === r.lag + '') ? {mean: r.mean, se: r.se, lag: r.lag} : null});
  } catch { bad++; }
  for (const b of Array.isArray(v.builds) ? v.builds : []) try {
    const gear = gearOf(cleanModel({characters: [{key: b.character, ...b.gear}], rounds: []}).characters[0]), name = String(b.name).slice(0, 120);
    if (!old.has(b.character + name + buildKey(gear))) builds.push({id: Date.now().toString(36) + builds.length, character: b.character, name, gear});
  } catch { bad++; }
  const some = PARTS.some(p => v.inventory?.[p]?.length);
  return {inventory: some ? readGood(JSON.stringify(v.inventory)).data : null, teams, builds, favorites: (Array.isArray(v.favorites) ? v.favorites : []).filter(k => everyone[k]), bad};
}
/** The answer to the chosen file in the import window. */
function backupStep(v) {
  const b = readBackup(v), take = {inventory: !!b.inventory && !hasMine()}, line = (on, put, text) => h('label', {class: 'check'}, h('input', {type: 'checkbox', checked: on, onchange: e => put(e.target.checked)}), text);
  return [h('p', {}, h('b', {}, T('A backup of this site.'))),
    b.inventory && line(take.inventory, on => { take.inventory = on; }, T('Inventory: {0}.', counts(b.inventory)) + (hasMine() ? ' ' + T('It replaces what is saved now: {0}.', counts(mine)) : '')),
    h('p', {}, T('New teams: {0}, new builds: {1}. They are added to what is here.', b.teams.length, b.builds.length)), b.bad > 0 && h('p', {class: 'warn'}, T('Could not be read: {0}', b.bad)),
    h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: guard(async () => {
      if (take.inventory) keepMine({...mine, ...b.inventory});
      if (b.builds.length) storeBuilds([...savedBuilds(), ...b.builds]);
      for (const k of b.favorites) favs.add(k);
      localStorage.setItem('fav', JSON.stringify([...favs]));
      // the first of the list is the latest one here too
      for (const x of [...b.teams].reverse()) { const {id} = await call('/api/save', {id: null, name: x.name, model: x.model, rating: x.rating}); if (x.note) putNote(id, x.note); }
      if (b.teams.length) await loadOwn();
      shut();
      say(T('Restored.'));
      await route();
    })}, T('Restore')))];
}
