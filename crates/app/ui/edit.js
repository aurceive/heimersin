'use strict';
// A team being worked on: its state, what is wrong with it and its calculation; the page is in desk.js. Loaded before base.js
// and uses its pieces when called.
//
// Every change goes through `change`, which writes a step for Undo (history.js) and keeps the team by itself. What is done with
// whole rotations goes through `manage` and is no step. Seals
// (`skill[unseal=2]`) name a team slot by number, so while editing they hold the character's key instead: the rotation text
// then survives any change of the team, and removing a character never touches it.

const SLOTS = 4, ROLLS = 20, LAGS = [[0, 10], [0, 4], [0, 20], [0, 0]];
const clone = x => JSON.parse(JSON.stringify(x));
const real = k => meta.alias[k] || k;

/** The model as it is edited: always six rounds, seals by name. */
function unpack(m) {
  const six = v => Array.from({length: 6}, (_, i) => sealNames(v[i] || '', m.characters));
  return {...clone(m), rounds: six(m.rounds), ...m.rotations && {rotations: m.rotations.map((r, i) => ({id: r.id || 'r' + i, name: r.name, ...r.rounds && {rounds: six(r.rounds)}, saved: six(r.saved || r.rounds || m.rounds)}))}};
}
const tidy = c => c.replace(/\s+/g, ' ').trim().replace(/[;\s]+$/, '');
const sealNames = (c, characters) => c.replace(/unseal=(\d+)/g, (s, n) => characters[n - 1] ? 'unseal=' + characters[n - 1].key : s);
/** The model as it is stored and played. A seal of a character who is not on the team stays as written. */
function pack(m) {
  const stored = v => { const x = v.map(c => tidy(c).replace(/unseal=([a-z_]\w*)/gi, (s, k) => { const n = m.characters.findIndex(x => x.key === real(k)); return n < 0 ? s : 'unseal=' + (n + 1); })); return x.some(Boolean) ? x : []; };
  const {rotations, ...rest} = clone(m), rounds = stored(m.rounds);
  // the saved text is written only while it differs, and the only rotation only if there is something to say about it
  const list = (rotations || []).map((r, i) => { const now = r.rounds ? stored(r.rounds) : rounds, saved = r.saved && stored(r.saved); return {...r.id && r.id !== 'r' + i && {id: r.id}, name: r.name, ...r.rounds && {rounds: now}, ...saved && saved.join('\n') !== now.join('\n') && {saved}}; });
  return {...rest, rounds, ...(list.length > 1 || list[0]?.name || list[0]?.saved) && {rotations: list}};
}
/** The model with its characters in another order; the seals follow them. */
const inOrder = (m, characters) => pack({...unpack(m), characters});
/** Kits that ask who stands next in the team: only here the order changes the fight itself (the second skill of Chiori). */
const ORDERED = ['chiori'];
/** The order of the characters in a fight. A team is a set, and the engine gives nearly the same number for any order, but what it does
    within one frame goes by the slots, which moves the last digits. So a team is always asked for in one order: that of the same team
    in the Base, so that the numbers agree to the last bit, or else by key. */
function castOrder(list) {
  if (list.some(x => ORDERED.includes(x.key))) return list;
  const base = baseTeams?.find(s => s.id === teamId(list.map(x => x.key)))?.characters || [], place = x => base.indexOf(teamKey(x.key));
  return [...list].sort((a, b) => place(a) - place(b) || (a.key < b.key ? -1 : 1));
}
/** The stored model without the rotations that are not chosen and the kind of the team. */
const chosenOnly = m => { const {rotations, ...x} = bareModel(pack(m)); return x; };
/** What a fight depends on. The order of the characters is not a part of it, see castOrder. */
const played = m => { const x = chosenOnly(m); return inOrder(x, castOrder(x.characters)); };
/** The order of fields differs between the server, the module and this page, so it must not matter. */
const flat = m => JSON.stringify(pack(m), (_, v) => v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => a < b ? -1 : 1)) : v);
const sameModel = (a, b) => flat(a) === flat(b);

// ---------------------------------------------------------------------------------------------
// State

let ed = null;
// unsaved copies of the previous editor: they are read once and kept as ordinary changes
const draftKey = id => 'edit:' + id;
const draftOf = id => { try { return modern(JSON.parse(localStorage.getItem(draftKey(id)))); } catch { return null; } };
/** Is it different from where this visit began? */
const changed = e => !sameModel(e.model, turned(e.base, idNow(e.model))) || e.name !== e.was || e.lag + '' !== e.wasLag + '';

function openEditor(id) {
  const x = own.find(y => y.id === id), saved = settleRotations(unpack(x ? x.model : {characters: [], rounds: [], dry: false}));
  if (ed?.id === id) {
    // written from elsewhere, such as by the search: it comes in as a change that can be undone
    if (!ed.unsaved && ed.kept && !sameModel(bareModel(ed.kept), bareModel(saved))) { const was = photoOf(ed.model); Object.assign(ed, {model: saved, kept: pack(saved), tag: null, result: null, busy: null, run: null, error: '', turn: ed.turn + 1}); record(ed, was); }
    return;
  }
  keepNow();
  splits.clear();
  atRound = 0;
  const name = x ? x.name : '', lag = x?.rating?.lag || LAGS[0], start = x && startOf(id), d = draftOf(id);
  clearTimeout(waiting);
  ed = {id, base: start?.model ? settleRotations(unpack(start.model)) : saved, was: start?.name ?? name, wasLag: start?.lag ?? lag, name: d?.name ?? name, lag: d?.lag ?? lag, model: d?.model ? settleRotations(unpack(d.model)) : clone(saved), kept: pack(saved), past: [], next: [], steps: 0, removed: [], shown: {}, tag: null, jumps: [], cuts: {}, against: AGAINST[start?.against] ? start.against : 'auto', mark: start?.mark ?? null, fights: new Map(), result: null, error: '', busy: null, turn: 0, place: null, unsaved: false};
  if (x) keepStart(ed);
  if (d) { record(ed, photoOf(saved)); keepSoon(); }
}

/** Change the model and answer with the step for `takeBack`. Changes with the same `tag` in a row, such as typing in one field, are undone together. */
function change(f, tag = null, redraw = true) {
  const e = ed, before = photoOf(e.model), was = e.model.characters.map(x => JSON.stringify(x));
  f(e.model);
  settleRotations(e.model);
  if (!stepOf(before, photoOf(e.model))) return null;
  const loose = settleSources(e.model, was), step = record(e, before, tag);
  touched(redraw);
  if (loose.length) say(T('Not as in your inventory, so it no longer follows it: {0}', teamNames(loose)), T('Undo'), () => takeBack(e, step));
  return step;
}
/** Do something with whole rotations: choose, add, name, save, delete. Only a text that changes by it is a step, of that rotation alone. */
function manage(f) {
  const was = photoOf(ed.model);
  f(ed.model);
  record(ed, was, null, true);
  // a saved rotation is a new beginning for the comparison, and so is a new one
  for (const r of ed.model.rotations) if (!was.rots.has(r.id) || !sameText(was.rots.get(r.id).saved, r.saved)) ed.cuts[r.id] = ed.steps;
  ed.tag = null;
  touched(true);
}
let waiting;
function touched(redraw) {
  keepSoon();
  clearTimeout(waiting);
  ed.turn++;
  // what does not change the fight, such as the order of the team, leaves its calculation alone
  if (ed.run?.key !== runKey(ed)) ed.run = ed.busy = null;
  ed.error = trouble(ed.model) ? '' : ed.error;
  if (redraw) drawEditor(); else { drawStatus(); drawSaves(); }
  waiting = setTimeout(play, 500);
}

// ---------------------------------------------------------------------------------------------
// The rotation text

/** The turns of a round: [{who, acts}]. `who` is empty for a wait or for code with conditions, which is shown as it is. */
function turns(c) {
  if (c.includes('{')) return c.trim() ? [{who: '', acts: [c.trim()]}] : [];
  return c.split(';').map(s => s.trim()).filter(Boolean).map(s => {
    if (s.startsWith('wait(')) return {who: '', acts: [s]};
    const i = s.indexOf(' ');
    return {who: real(i < 0 ? s : s.slice(0, i)), acts: i < 0 ? [] : s.slice(i + 1).split(/,(?![^[]*\])/).map(a => a.trim()).filter(Boolean)};
  });
}
const write = v => v.map(e => e.who ? `${e.who} ${e.acts.join(', ')}`.trim() : e.acts.join('')).join('; ');
const plain = c => !c.includes('{');
/** All turns of a round, those under conditions too; none if it has variables or functions. */
const allTurns = c => turnsIn(treeOf(c) || []);
/** Rewrite the turns in every round that has no variables or functions: `f(turn)` gives the new turn or nothing, `g(condition)` the new condition. */
const rewrite = (m, f, g) => { m.rounds = m.rounds.map(c => { const v = treeOf(c); return v ? codeOf(mapTree(v, f, g)) : c; }); };

/** Actions another character can take over: no parameters, and only what they are able to do. */
const OTHER = {danica: /^(charge|dash|jump|walk)/, anastasya: /^charge/, faruzan: /^charge/, fischl: /^charge/};
function handOver(m, from, to) {
  rewrite(m, e => {
    if (e.who !== from) return {...e, acts: e.acts.map(a => a.replace('unseal=' + from, 'unseal=' + to))};
    const acts = e.acts.filter(a => !a.includes('unseal=') && !/^(aim|high_plunge)/.test(a) && !OTHER[to]?.test(a)).map(a => a.replace(/\[.*?\]/, '')).map(a => a === 'burst' ? 'burst?' : a);
    return acts.length && {who: to, acts};
  }, c => c.replace(/\.(\w+)(?=\.)/g, (s, k) => real(k) === from ? '.' + to : s));
}

/** A readable action: [short sign, full name]. */
function sign(a) {
  const {w, p, soft, time, gate, n} = partsOf(a) || {}, rest = gate && restOf(gate);
  if (!w) return [a, a];
  const [t, name] = keyName({action: w, params: Object.fromEntries((p || '').split(',').filter(Boolean).map(x => x.split('=')))});
  const seal = p?.match(/unseal=(\w+)/)?.[1];
  const label = seal && isNaN(seal) ? `E→${character(seal).name}` : t;
  return [label + (n > 1 ? (w === 'attack' ? '' : '×') + n : '') + (soft ? '?' + time : '') + (isRounds(gate) ? `(${roundsText(gate)})` : rest ? `(${character(rest.who).name} ${rest.w === 'skill' ? 'E' : 'Q'}>${timeOf(rest.f)})` : ''), gate ? (time ? `${T('{0}, if ready within {1} s', name, secondsOf(time))}, ${gateInWords(gate)}` : soft ? T('{0}, only if ready and {1}', name, gateInWords(gate)) : `${name}, ${gateInWords(gate)}`) : seal ? T('Skill, seal {0}', isNaN(seal) ? character(seal).name : seal) : time ? T('{0}, if ready within {1} s', name, secondsOf(time)) : soft ? T('{0}, only if ready', name) : name];
}

/** The same in every rotation of the team and in what is saved of it, for a character who leaves. */
function handOverAll(m, from, to) {
  handOver(m, from, to);
  for (const r of m.rotations || []) for (const k of ['rounds', 'saved']) if (r[k]) { const x = {rounds: r[k]}; handOver(x, from, to); r[k] = x.rounds; }
}

// ---------------------------------------------------------------------------------------------
// Several rotations of one team. `rotations` is [{id, name, rounds, saved}] in the user's order; the chosen one has no rounds there,
// they are the `rounds` of the model. So whatever plays, edits or reads a team without knowing about this works with the chosen one.
// The rounds are the text on the screen, with changes that are not saved; `saved` is the version that Discard goes back to. A team
// that is being edited always has the list; a stored one has it only if there is something to say, see `pack`.

const MOST_ROTATIONS = 20;
const chosenOf = m => m.rotations ? m.rotations.findIndex(r => !r.rounds) : 0;
function chooseRotation(m, i) {
  const now = m.rotations[chosenOf(m)], next = m.rotations[i];
  if (now === next) return;
  now.rounds = m.rounds;
  m.rounds = next.rounds;
  delete next.rounds;
}
const several = m => m.rotations?.length > 1;
const rotationNow = m => m.rotations[chosenOf(m)];
const unwritten = v => !v.some(c => c.trim());
const unsaved = (m, r = rotationNow(m)) => !sameText(textOf(m, r), r.saved);
/** The list as an edited team has it: what is missing in it is filled in. */
function settleRotations(m) {
  if (!m.rotations?.length) m.rotations = [{id: 'r0', name: ''}];
  m.rotations.forEach((r, i) => { r.id ||= 'r' + i; r.saved ||= [...textOf(m, r)]; });
  return m;
}
/** The same team with another of its rotations chosen, if it has that one. */
function turned(m, id) {
  const i = m.rotations.findIndex(r => r.id === id);
  if (i < 0 || i === chosenOf(m)) return m;
  const x = clone(m);
  chooseRotation(x, i);
  return x;
}
const newId = () => 'n' + Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
/** Add a rotation that is saved as it comes, and choose it. Without a name it gets the next number. */
function addRotation(m, rounds, name) {
  const taken = n => m.rotations.some(r => r.name === n);
  // the only one has had no name so far
  rotationNow(m).name ||= T('Rotation {0}', 1);
  let n = m.rotations.length + 1;
  while (taken(T('Rotation {0}', n))) n++;
  m.rotations.push({id: newId(), name: name || T('Rotation {0}', n), rounds, saved: [...rounds]});
  chooseRotation(m, m.rotations.length - 1);
}
/** The name of a copy: the same one with the next free number. */
function nextName(m, name) {
  const [, word, n] = name.match(/^(.*?)(?: (\d+))?$/);
  let i = (+n || 1) + 1;
  while (m.rotations.some(r => r.name === `${word} ${i}`)) i++;
  return `${word} ${i}`;
}
function removeRotation(m, i) {
  if (i === chosenOf(m)) chooseRotation(m, i ? i - 1 : 1);
  m.rotations.splice(i, 1);
}
/** Bring in a whole rotation. Where nothing was written it is saved as it comes; elsewhere it is a change like any other. */
function bring(m, f) {
  const r = rotationNow(m), first = unwritten(m.rounds) && unwritten(r.saved);
  f(m);
  if (first) r.saved = [...m.rounds];
}

// ---------------------------------------------------------------------------------------------
// What is wrong with the team

/** What is wrong with the team itself, whatever the rotation: {text, fixes}, or nothing. */
function unfit(m) {
  const keys = m.characters.map(x => x.key);
  if (!keys.length) return {text: T('Choose one to four characters.'), fixes: []};
  const over = m.characters.find(x => !x.own && x.free.reduce((a, b) => a + b) !== ROLLS);
  if (over) return {text: T('{0}: {1} free rolls instead of 20.', character(over.key).name, over.free.reduce((a, b) => a + b)), fixes: []};
}
/** What prevents a calculation: {text, fixes: [[label, change]]}, or nothing. */
function trouble(m) {
  const bad = unfit(m);
  if (bad) return bad;
  const keys = m.characters.map(x => x.key), at = k => m.rounds.findIndex(c => allTurns(c).some(e => e.who === k));
  if (!m.rounds.some(c => c.trim())) return {text: T('There is no rotation yet.'), fixes: [], begin: true};
  const none = m.rounds.findIndex(c => !c.trim());
  if (none >= 0) return {text: T('Round {0} is empty: a fight has exactly six rounds.', none + 1), fixes: none ? [[T('Repeat round {0}', none), m => { for (let i = none; i < 6 && !m.rounds[i].trim(); i++) m.rounds[i] = m.rounds[none - 1]; }]] : []};
  const bare = m.rounds.flatMap(allTurns).find(e => e.who && !e.acts.length);
  if (bare) return {text: T('{0} has a turn without actions.', character(bare.who).name), fixes: [], quiet: true};
  const idle = keys.find(k => m.rounds.every(treeOf) && at(k) < 0);
  const odd = m.rounds.flatMap(allTurns).find(e => e.who && !keys.includes(e.who))?.who;
  if (odd) return {text: T('Round {0}: {1} is not on this team.', at(odd) + 1, character(odd).name), fixes: [idle && [T('Give these turns to {0}', character(idle).name), m => handOver(m, odd, idle)], [T('Remove these turns'), m => rewrite(m, e => e.who !== odd && {...e, acts: e.acts.filter(a => !a.includes('unseal=' + odd))})]].filter(Boolean)};
  const seal = m.rounds.join(' ').match(/unseal=([a-z_]\w*)/gi)?.map(s => real(s.slice(7))).find(k => !keys.includes(k));
  if (seal) return {text: T('A seal is meant for {0}, who is not on this team.', character(seal).name), fixes: [[T('Remove these actions'), m => rewrite(m, e => ({...e, acts: e.acts.filter(a => !a.includes('unseal=' + seal))}))]]};
  if (idle) return {text: T('{0} has no turns in the rotation.', character(idle).name), fixes: [[T('Add a turn to every round'), m => { m.rounds = m.rounds.map(c => `${idle} skill, burst?; ${c}`); }]]};
}
/** A fight's error in plain words, if it is a known one. */
/** [character, the highest constellation the simulator supports], if that is what the error is about. */
const limitOf = e => { const c = e.match(/(\w+) c(\d)\+? is not implemented/); return c && [real(c[1]), c[2] - 1]; };
function explain(e) {
  const c = limitOf(e);
  return c ? T('{0}: the simulator does not support constellation {1} yet.', character(c[0]).name, c[1] + 1) : T('The fight failed: {0}', T(e.replace(/^parse: ln\d+: /, '')));
}

// ---------------------------------------------------------------------------------------------
// The calculation

/** The mean difference on the same rolls, as a share, and its error. */
function versus(a, b) {
  const n = a.length, m = b.reduce((x, y) => x + y) / n, d = a.map((x, i) => (x - b[i]) / m), k = d.reduce((x, y) => x + y) / n;
  return [k, Math.sqrt(d.reduce((x, y) => x + (y - k) ** 2, 0) / (n - 1) / n)];
}
/** The constellation came from the inventory and the simulator lacks it: go on with the highest one it has. It is a part of
    the change that brought it, so Undo does not stop here. One chosen by hand, or of a theoretical character, is left alone: the page offers the change. */
function lowerMine(e, [k, top]) {
  const x = e.model.characters.find(x => x.key === k), theirs = !!x?.linked && !!mineCharacter(k) && [mineCharacter(k).constellation, consOf(k)].includes(x.cons);
  learnLimit(k, top);
  if (!theirs || x.cons <= top) return false;
  x.cons = top;
  e.turn++;
  keepSoon();
  drawEditor();
  return true;
}
/** The inventory has changed the open team into `next`. That is a change to compare with, though not a step of Undo. */
function jumped(next) {
  const e = ed, last = e.jumps.at(-1), at = e.past.at(-1)?.n ?? 0;
  // the change of the inventory was taken back
  if (last?.at === at && sameModel(played({...next, characters: last.characters}), played(next))) e.jumps.pop(); else e.jumps.push({at, n: ++e.steps, characters: clone(e.model.characters)});
}
/** What the change in hand is compared with. A rotation is compared with its saved version, however many edits ago that was. The gear
    has none, so it is compared with the team before its change. The later of the two is in hand, and Save ends both. */
function inHand(e) {
  const now = played(e.model), dirty = {kind: 'saved', m: {...e.model, rounds: rotationNow(e.model).saved}}, cut = e.cuts[idNow(e.model)] ?? 0;
  for (const {n, m, gear} of earlier(e)) {
    if (n <= cut) break;
    if (!sameModel(played(m), now)) return gear ? {kind: 'gear', m} : unsaved(e.model) ? dirty : null;
  }
  // the edits are of an earlier visit, or Undo went back past Save
  return unsaved(e.model) ? dirty : null;
}
/** What the damage can be compared with: the above, the same rotation at the start of this visit and a version chosen by the user.
    One that cannot be played is no answer. */
const AGAINST = {
  auto: e => { const x = inHand(e); return x && !trouble(x.m) ? x.m : null; },
  start: e => { const id = idNow(e.model), m = e.base.rotations.some(r => r.id === id) && turned(e.base, id); return !m || trouble(m) ? null : m; },
  mark: e => e.mark && !trouble(e.mark) ? e.mark : null,
};
const againstOf = e => AGAINST[e.against](e);
/** What a calculation answers: the fight and what it is compared with. */
const runKey = e => { const v = againstOf(e); return [flat(played(e.model)), v && flat(played(v)), e.lag].join('|'); };
/** The fight of a version to compare with; nothing if it cannot be played to the end. */
async function fightOf(e, version) {
  const x = played(version), key = flat(x) + e.lag;
  if (!e.fights.has(key)) {
    const [r] = await call('/api/eval', {items: [x], lag: e.lag, rolls: 300, detail: false});
    keepFight(e, key, r);
  }
  return e.fights.get(key);
}
function keepFight(e, key, r) {
  e.fights.delete(key);
  e.fights.set(key, r.error || 2 * r.whole < r.each.length ? null : {mean: r.mean, each: r.each});
  if (e.fights.size > 30) e.fights.delete(e.fights.keys().next().value);
}
function play() {
  const e = ed;
  if (trouble(e.model)) { e.result = e.run = null; drawRotations(); return drawStatus(); }
  if (e.run?.key === runKey(e)) { drawRotations(); return e.busy; }
  const mine = e.run = {key: runKey(e)}, ok = () => ed === e && e.run === mine;
  const run = async () => {
    let failed = false;
    try {
      const one = async (m, lag, detail) => { const [x] = await call('/api/eval', {items: [m], lag, rolls: 300, detail}); if (x.error) throw Object.assign(new Error(explain(x.error)), {limit: limitOf(x.error)}); return x; };
      const m = played(e.model), of = idNow(e.model), x = await one(m, e.lag, true);
      if (!ok()) return;
      e.error = '';
      e.limit = null;
      e.result = {...x, model: m, lag: e.lag, of, vs: null, before: e.result?.detail && e.result.of === of && flat(e.result.model) !== flat(m) && e.result.lag + '' === e.lag + '' ? roundSpans(e.result.detail).map(r => r.len) : null};
      keepFight(e, flat(m) + e.lag, x);
      const version = againstOf(e), was = version && await fightOf(e, version).catch(() => null);
      if (ok() && was) e.result.vs = {gain: versus(x.each, was.each), mean: was.mean};
    } catch (err) {
      if (!ok()) return;
      e.run = null;
      failed = true;
      if (err.limit && lowerMine(e, err.limit)) return play();
      e.error = err.message;
      e.limit = err.limit;
      e.result = null;
    }
    if (!failed && !ok()) return;
    e.busy = null;
    // the number goes to the lists too
    if (fresh(e) && 2 * e.result.whole >= e.result.each.length && own.some(x => x.id === e.id && !x.rating)) e.unsaved = true;
    if (e.unsaved) keepNow(e); else redrawOwn();
    if ($('status')) { drawStatus(); drawResult(); }
  };
  e.busy = run();
  drawStatus();
  return e.busy;
}

/** Fit artifacts from the inventory to the version on the screen, for `who` or for the last choice. */
function pickEdited(who) {
  const e = ed;
  if (who) picking.who = [who];
  const use = (list, guns) => { if (ed === e) change(m => putFound(m, list, guns)); };
  pickDialog({e, m: played(e.model), lag: e.lag, detail: e.result?.detail, use});
}
/** Search from the team as it is now. Without a playable rotation the found one goes right into it. */
function searchEdited() {
  const e = ed;
  searchDialog({model: pack(e.model), name: nameOf(e), lag: e.lag, here: !!trouble(e.model), into: async () => { e.unsaved ||= e.id === 'new'; await keepNow(e); return e.id; }, from: async () => { e.unsaved ||= e.id === 'new'; await keepNow(e); return {href: deskLink(e.id), name: nameOf(e)}; }});
}

// ---------------------------------------------------------------------------------------------
// The window for choosing

// registered before the router's: the window of the new address opens after this one is gone
addEventListener('hashchange', () => { const d = $('dialog'); if (d) { d.back = null; shut(); } });
/** A dialog. A press that starts inside never closes it, and leaving the page does. */
function dialog(...kids) {
  let d = $('dialog');
  if (!d) {
    document.body.append(d = h('dialog', {id: 'dialog'}));
    const beyond = e => { const r = d.getBoundingClientRect(); return e.target === d && (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom); };
    let outside = false;
    d.addEventListener('pointerdown', e => { outside = beyond(e); });
    d.addEventListener('click', e => { if (outside && beyond(e)) shut(); });
    d.addEventListener('cancel', e => { if (e.target === d) { e.preventDefault(); shut(); } });
    // after a Back the browser may refuse to let `cancel` be prevented and close the whole window, so a level is left by the key
    // on the window: the focus is on the body once the pressed button is redrawn
    addEventListener('keydown', e => { if (e.key === 'Escape' && d.open && d.back && !e.defaultPrevented && !document.querySelector('dialog.pick-window[open], .menu') && !(e.target.type === 'search' && e.target.value)) { e.preventDefault(); shut(); } });
    d.addEventListener('close', () => {
      // another window has taken its place
      if (d.open) return;
      document.body.append($('tip'));
      d.about = null;
      if (windowAt()) leaveWindow();
      else if (behind) { behind = false; route(); }
      syncGuard();
    });
  }
  Object.assign(d, {className: '', back: null, about: null, leave: null});
  // the message stays within reach: everything outside an open dialog cannot be pressed
  const tip = $('tip');
  $('hint')?.remove();
  d.replaceChildren(...kids.flat(9).filter(Boolean), tip);
  if (!d.open) d.showModal();
  // after `back` is set, which the caller does next
  queueMicrotask(syncGuard);
}
/** The page behind the dialog is out of date and is redrawn when it closes. */
let behind = false;
/** Close the dialog, or go back to the one it was opened from: `back` is set by whoever opened it. So is `leave`: it is asked
    first and may return what to do once the dialog is gone, such as offering the unsaved changes back. */
const shut = () => { const d = $('dialog'), back = d.back, after = d.leave?.(); d.back = d.leave = null; if (back) back(); else d.close(); after?.(); };
const dialogHead = title => h('div', {class: 'dialog-head'}, h('h2', {}, title), tool('close', T('Close'), shut));
/** Choose from a list: {key, name, words, node, note, off}. One is taken at a press, several with a button. */
function choose({title, note, list, chosen = [], most = 1, elements, done}) {
  let got = [...chosen], el = '';
  const box = h('div', {class: 'options'});
  const fill = () => {
    const w = input.value.trim().toLowerCase();
    const some = list.filter(x => (!el || x.element === el) && (!w || x.words.toLowerCase().includes(w)));
    box.replaceChildren(...some.map(x => h('button', {type: 'button', class: 'option', style: x.style, disabled: x.off, 'aria-pressed': String(got.includes(x.key)), onclick: () => {
      if (most === 1) { shut(); done([x.key]); return; }
      got = got.includes(x.key) ? got.filter(k => k !== x.key) : [...got, x.key].slice(-most);
      fill();
      [...box.children].find(b => b.dataset.key === x.key)?.focus();
    }, 'data-key': x.key}, x.node, h('span', {}, h('b', {}, x.name), x.note && h('span', {class: 'dim small'}, x.note)))), ...some.length ? [] : [empty(T('Nothing found.'))]);
  };
  const input = h('input', {type: 'search', placeholder: T('Search'), 'aria-label': T('Search'), oninput: fill});
  const els = elements ? Object.entries(ELEMENT).filter(([k]) => list.some(x => x.element === k)).map(([k, n]) => h('button', {type: 'button', title: T(n), 'aria-label': T(n), 'aria-pressed': 'false', onclick: e => { el = el === k ? '' : k; for (const b of els) b.setAttribute('aria-pressed', String(b === e.currentTarget && !!el)); fill(); }}, icon(k))) : [];
  fill();
  dialog(dialogHead(title), note && empty(note), h('div', {class: 'list-bar'}, h('label', {class: 'find'}, icon('search'), input), els.length > 0 && h('div', {class: 'toggles', role: 'group', 'aria-label': T('Element')}, els)), box,
    most > 1 && h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: () => { shut(); done(got); }}, T('Done')), h('button', {type: 'button', onclick: () => { got = []; fill(); }}, T('Clear'))));
  input.focus();
}
const words = x => [x.ru, x.en, x.key].join(' ');

/** A character's starting gear: their best build in the Base, or a simple one. */
async function gearFor(k) {
  const q = teamKey(k), s = baseTeams.filter(s => s.characters.includes(q)).sort((a, b) => peak(b).mean - peak(a).mean)[0];
  if (s) {
    const d = await baseTeam(s.id), c = d.calcs.filter(c => c.energy === 'usual').sort((a, b) => levelKey(a.level).length - levelKey(b.level).length || b.mean - a.mean)[0], x = c?.characters.find(x => x.key === k);
    if (x) return clone(x);
  }
  const w = meta.weapons.find(w => w.class === pick[k].class);
  const x = {key: k, cons: character(k).cons || 0, talents: [10, 10, 10], weapon: w.key, refine: w.refine, params: clone(w.params), sets: [], sands: 'atk%', goblet: 'atk%', circlet: 'cd', free: Array(10).fill(0)};
  for (const s of ['cr', 'cd', 'atk%', 'er']) { const i = meta.subs.indexOf(s); x.free[i] = Math.min(room(x, i), ROLLS - x.free.reduce((a, b) => a + b)); }
  return x;
}
/** What a character joins a team with: what they wear in the inventory, or else the build above. */
async function startGear(k) {
  const x = await gearFor(k);
  if (geared(k)) wearMine(x);
  return joinUpgrades(x, ed.model);
}
const gearWords = () => mine.characters.some(c => geared(low(c.key))) ? T('Yours come in what they wear in your inventory, the others in their best build in the Base.') : T('The gear is their best build in the Base; you can change it.');
/** Free rolls that fit in one stat: two for every artifact whose main stat is another. */
const room = (x, i) => 2 * ['hp', 'atk', x.sands, x.goblet, x.circlet].filter(k => k !== meta.subs[i]).length;

function chooseCharacter(n) {
  const keys = ed.model.characters.map(x => x.key), now = keys[n], rest = keys.filter(k => k !== now), e = ed;
  characterGrid(now ? T('Replace {0}', character(now).name) : T('Add a character'), {now, mineFirst: true, note: (now ? T('The new character takes over the turns.') + ' ' : '') + gearWords(),
    list: meta.characters.map(x => ({...character(x.key), key: x.key, name: character(x.key).name + twin(x.key)})), off: k => rest.includes(k) ? T('already on the team') : '',
    on: guard(async k => {
      shut();
      if (k === now) return;
      const x = await startGear(k);
      if (ed !== e) return;
      change(m => { if (now) { m.characters[n] = x; handOverAll(m, now, k); } else m.characters.push(x); });
    })});
}
const edit1 = (k, f, tag, redraw) => change(m => { const x = m.characters.find(x => x.key === k); f(x); x.free = x.free.map((r, i) => Math.min(r, room(x, i))); }, tag, redraw);
function chooseWeapon(x) {
  armGrid(T('Weapon'), {cls: character(x.key).weapon, now: x.weapon, team: x.key, list: meta.weapons.filter(w => w.class === pick[x.key].class).map(w => ({...w, ...arms[w.key]})),
    on: k => { shut(); if (k !== x.weapon) edit1(x.key, x => Object.assign(x, {weapon: k, refine: pick[k].refine, params: clone(pick[k].params), arm: undefined})); }});
}
function chooseSets(x) {
  choose({title: T('Artifact sets'), note: T('One set is four pieces, two sets are two pieces each.'), most: 2, chosen: x.sets.map(p => p.key), list: [...meta.sets].sort((a, b) => newer(a.key, b.key)).map(s => ({key: s.key, name: s.name, words: words(s), node: suitFace(s.key)})),
    done: v => edit1(x.key, x => { if (v.join() !== x.sets.map(p => p.key).join()) x.sets = v.map(key => ({key, count: v.length === 1 ? 4 : 2})); })});
}
/** Take the whole team from a link, a file or a config. */
function importHere() {
  const e = ed;
  takeDialog(T('Import a rotation or a team'), T('A rotation in the short notation replaces only the rotation. A link, a file or a gcsim config replaces the team too. You can undo this.'), v => { if (ed !== e) return; if (v.lag) e.lag = v.lag; if (!e.name && v.name) e.name = v.name; change(m => { if (v.notes) { bring(m, m => { m.rounds = unpack(v.model).rounds; }); return; } delete m.rotations; Object.assign(m, unpack(v.model)); }); const told = v.notes || v.told; if (told?.length) say(told.join('. ')); }, e.model);
}
/** All the characters at once. Those who stay keep their gear, and a new one takes over the turns of the one they replace. */
function chooseTeam() {
  const e = ed, was = e.model.characters.map(x => x.key), got = [...was];
  characterGrid(T('Choose the team'), {mineFirst: true, team: got, note: T('Up to four characters.') + ' ' + gearWords(), list: meta.characters.map(x => ({...character(x.key), key: x.key, name: character(x.key).name + twin(x.key)})),
    off: k => got.includes(k) ? '' : got.length >= SLOTS ? T('the team is full') : got.some(y => teamKey(y) === teamKey(k)) ? T('already on the team') : '',
    on: guard(async keys => {
      const come = keys.filter(k => !was.includes(k)), gone = was.filter(k => !keys.includes(k)), gear = new Map(await Promise.all(come.map(async k => [k, await startGear(k)])));
      if (ed === e) change(m => { m.characters = keys.map(k => m.characters.find(x => x.key === k) || gear.get(k)); gone.forEach((k, i) => { if (come[i]) handOverAll(m, k, come[i]); }); });
    })});
}

addEventListener('keydown', e => {
  if (!$('editor') || $('dialog')?.open || !(e.ctrlKey || e.metaKey) || e.altKey) return;
  if (e.code === 'KeyS' && !e.shiftKey && $('ed-saves')) { e.preventDefault(); saveRotation(); return; }
  if (e.target.matches('textarea,input')) return;
  const k = e.code === 'KeyZ' ? e.shiftKey ? redo : undo : e.code === 'KeyY' ? redo : null;
  if (k) { e.preventDefault(); k(); }
});
