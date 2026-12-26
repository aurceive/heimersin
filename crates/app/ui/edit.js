'use strict';
// The team editor: #edit/new and #edit/<variant>. Loaded before base.js and uses its pieces when called.
//
// Every change goes through `change`, which keeps the previous state for Undo and an unsaved copy in the browser. Seals
// (`skill[unseal=2]`) name a team slot by number, so while editing they hold the character's key instead: the rotation text
// then survives any change of the team, and removing a character never touches it.

const SLOTS = 4, ROLLS = 20, LAGS = [[0, 10], [0, 4], [0, 20], [0, 0]];
const clone = x => JSON.parse(JSON.stringify(x));
const real = k => meta.alias[k] || k;

/** The model as it is edited: always six rounds, seals by name. */
function unpack(m) {
  const circles = Array.from({length: 6}, (_, i) => m.circles[i] || '');
  return {...clone(m), circles: circles.map(c => sealNames(c, m.heroes))};
}
const sealNames = (c, heroes) => c.replace(/unseal=(\d+)/g, (s, n) => heroes[n - 1] ? 'unseal=' + heroes[n - 1].key : s);
/** The model as it is stored and played. A seal of a character who is not on the team stays as written. */
function pack(m) {
  const circles = m.circles.map(c => c.replace(/\s+/g, ' ').trim().replace(/[;\s]+$/, '').replace(/unseal=([a-z_]\w*)/gi, (s, k) => { const n = m.heroes.findIndex(x => x.key === real(k)); return n < 0 ? s : 'unseal=' + (n + 1); }));
  return {...clone(m), circles: circles.some(Boolean) ? circles : []};
}
/** The order of fields differs between the server, the module and this page, so it must not matter. */
const flat = m => JSON.stringify(pack(m), (_, v) => v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => a < b ? -1 : 1)) : v);
const sameModel = (a, b) => flat(a) === flat(b);

// ---------------------------------------------------------------------------------------------
// State

let ed = null;
const draftKey = id => 'edit:' + id;
const draftOf = id => { try { return JSON.parse(localStorage.getItem(draftKey(id))); } catch { return null; } };
function keepDraft() {
  try {
    if (dirty()) localStorage.setItem(draftKey(ed.id), JSON.stringify({model: ed.model, name: ed.name, lag: ed.lag}));
    else localStorage.removeItem(draftKey(ed.id));
  } catch { /* no space: the changes live until the page is closed */ }
}
const dirty = () => !sameModel(ed.model, ed.base) || ed.name !== ed.was || ed.lag + '' !== ed.wasLag + '';

function openEditor(id) {
  const x = own.find(y => y.id === id), saved = x ? unpack(x.model) : unpack({heroes: [], circles: [], dry: false}), d = draftOf(id);
  // back to the same team: keep the history, unless the saved one has changed elsewhere
  if (ed?.id === id && sameModel(ed.base, saved)) return;
  const name = x ? x.name : '', lag = x?.rating?.lag || LAGS[0];
  clearTimeout(waiting);
  ed = {id, base: saved, was: name, wasLag: lag, name: d?.name ?? name, lag: d?.lag ?? lag, model: d?.model ?? clone(saved), past: [], next: [], tag: null, each: null, result: null, error: '', busy: null, turn: 0};
}

/** Change the model. Changes with the same `tag` in a row, such as typing in one field, are undone together. */
function change(f, tag = null, redraw = true) {
  const before = JSON.stringify(ed.model);
  f(ed.model);
  if (JSON.stringify(ed.model) === before) return;
  if (!tag || ed.tag !== tag) ed.past.push(before);
  ed.tag = tag;
  ed.next = [];
  touched(redraw);
}
function travel(from, to) {
  if (!from.length) return;
  to.push(JSON.stringify(ed.model));
  ed.model = JSON.parse(from.pop());
  ed.tag = null;
  touched(true);
}
const undo = () => travel(ed.past, ed.next), redo = () => travel(ed.next, ed.past);
let waiting;
function touched(redraw) {
  keepDraft();
  clearTimeout(waiting);
  ed.turn++;
  ed.busy = null;
  ed.error = trouble(ed.model) ? '' : ed.error;
  if (redraw) drawEditor(); else drawStatus();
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
/** Rewrite the turns of one character in every round without conditions: `f(turn)` gives the new turn or nothing. */
const rewrite = (m, f) => { m.circles = m.circles.map(c => plain(c) ? write(turns(c).map(f).filter(Boolean)) : c); };

/** Actions another character can take over: no parameters, and only what they are able to do. */
const OTHER = {danica: /^(charge|dash|jump|walk)/, anastasya: /^charge/, faruzan: /^charge/};
function handOver(m, from, to) {
  rewrite(m, e => {
    if (e.who !== from) return {...e, acts: e.acts.map(a => a.replace('unseal=' + from, 'unseal=' + to))};
    const acts = e.acts.filter(a => !a.includes('unseal=') && !a.startsWith('aim') && !OTHER[to]?.test(a)).map(a => a.replace(/\[.*?\]/, '')).map(a => a === 'burst' ? 'burst?' : a);
    return acts.length && {who: to, acts};
  });
}

/** A readable action: [short sign, full name]. */
function sign(a) {
  const [, w, p, soft, n] = a.match(/^(\w+)(?:\[(.*?)\])?(\?)?(?::(\d+))?$/) || [];
  if (!w) return [a, a];
  const [t, name] = keyName({action: w, params: Object.fromEntries((p || '').split(',').filter(Boolean).map(x => x.split('=')))});
  const seal = p?.match(/unseal=(\w+)/)?.[1];
  const label = seal && isNaN(seal) ? `${T('E')}→${hero(seal).name}` : t;
  return [label + (n && n > 1 ? (w === 'attack' ? '' : '×') + n : '') + (soft ? '?' : ''), seal ? T('Skill, seal {0}', isNaN(seal) ? hero(seal).name : seal) : soft ? T('{0}, only if ready', name) : name];
}
const shown = (c, keys) => turns(c).map(e => h('span', {class: 'turn' + (e.who && !keys.includes(e.who) ? ' odd' : ''), style: e.who && tint(e.who, keys)},
  e.who ? [everyone[inSquad(e.who)] && face(e.who, 'round'), h('b', {}, hero(e.who).name)] : null, e.acts.map(a => { const [t, n] = e.who ? sign(a) : [a, a]; return h('span', {class: 'act', title: n}, t); })));

// ---------------------------------------------------------------------------------------------
// What is wrong with the team

const REACTION = {pyrocryo: 'Melt', pyrohydro: 'Vaporize', pyroelectro: 'Overloaded', cryohydro: 'Frozen'};
/** A reaction the simulator does not support, if these characters would trigger one. */
function clash(keys) {
  const of = e => keys.find(k => hero(k).element === e), c = meta.clashes.find(([a, b]) => of(a) && of(b));
  return c && T('The simulator does not support {0} yet, so {1} and {2} cannot be calculated together.', T(REACTION[c[0] + c[1]]), hero(of(c[0])).name, hero(of(c[1])).name);
}
/** What is wrong with the team itself, whatever the rotation: {text, fixes}, or nothing. */
function unfit(m) {
  const keys = m.heroes.map(x => x.key);
  if (!keys.length) return {text: T('Choose one to four characters.'), fixes: []};
  const no = clash(keys);
  if (no) return {text: no, fixes: []};
  const over = m.heroes.find(x => !x.own && x.free.reduce((a, b) => a + b) !== ROLLS);
  if (over) return {text: T('{0}: {1} free rolls instead of 20.', hero(over.key).name, over.free.reduce((a, b) => a + b)), fixes: []};
}
/** What prevents a calculation: {text, fixes: [[label, change]]}, or nothing. */
function trouble(m) {
  const bad = unfit(m);
  if (bad) return bad;
  const keys = m.heroes.map(x => x.key), at = k => m.circles.findIndex(c => plain(c) && turns(c).some(e => e.who === k));
  const start = c => write(keys.map(k => ({who: k, acts: ['skill', 'burst?']})));
  if (!m.circles.some(c => c.trim())) {
    const s = squads.find(x => x.id === squadId(keys));
    return {text: T('There is no rotation yet. Write the rounds below or start from a ready one.'), fixes: [s && [T('Take the best one from the Base'), async () => { const d = await squad(s.id), c = d.calcs.filter(c => c.energy === (m.dry ? 'none' : 'usual')).concat(d.calcs).sort((a, b) => (b.energy === (m.dry ? 'none' : 'usual')) - (a.energy === (m.dry ? 'none' : 'usual')) || b.mean - a.mean)[0], r = d.rotations.find(r => r.id === c.rotation); return m => { m.circles = unpack({heroes: c.heroes, circles: r.circles, dry: false}).circles; }; }], [T('Everyone uses skill and burst'), m => { m.circles = m.circles.map(start); }]].filter(Boolean)};
  }
  const none = m.circles.findIndex(c => !c.trim());
  if (none >= 0) return {text: T('Round {0} is empty: a fight has exactly six rounds.', none + 1), fixes: none ? [[T('Repeat round {0}', none), m => { m.circles[none] = m.circles[none - 1]; }]] : []};
  const idle = keys.find(k => m.circles.every(plain) && at(k) < 0);
  const odd = m.circles.filter(plain).flatMap(turns).find(e => e.who && !keys.includes(e.who))?.who;
  if (odd) return {text: T('Round {0}: {1} is not on this team.', at(odd) + 1, hero(odd).name), fixes: [idle && [T('Give these turns to {0}', hero(idle).name), m => handOver(m, odd, idle)], [T('Remove these turns'), m => rewrite(m, e => e.who !== odd && {...e, acts: e.acts.filter(a => !a.includes('unseal=' + odd))})]].filter(Boolean)};
  const seal = m.circles.join(' ').match(/unseal=([a-z_]\w*)/gi)?.map(s => real(s.slice(7))).find(k => !keys.includes(k));
  if (seal) return {text: T('A seal is meant for {0}, who is not on this team.', hero(seal).name), fixes: [[T('Remove these actions'), m => rewrite(m, e => ({...e, acts: e.acts.filter(a => !a.includes('unseal=' + seal))}))]]};
  if (idle) return {text: T('{0} has no turns in the rotation.', hero(idle).name), fixes: [[T('Add a turn to every round'), m => { m.circles = m.circles.map(c => `${idle} skill, burst?; ${c}`); }]]};
}
/** A fight's error in plain words, if it is a known one. */
/** [character, the highest constellation the simulator supports], if that is what the error is about. */
const limitOf = e => { const c = e.match(/(\w+) c(\d)\+? is not implemented/); return c && [real(c[1]), c[2] - 1]; };
function explain(e) {
  const c = limitOf(e);
  return c ? T('{0}: the simulator does not support constellation {1} yet.', hero(c[0]).name, c[1] + 1) : T('The fight failed: {0}', T(e.replace(/^parse: ln\d+: /, '')));
}

// ---------------------------------------------------------------------------------------------
// The calculation

/** The mean difference on the same rolls, as a share, and its error. */
function versus(a, b) {
  const n = a.length, m = b.reduce((x, y) => x + y) / n, d = a.map((x, i) => (x - b[i]) / m), k = d.reduce((x, y) => x + y) / n;
  return [k, Math.sqrt(d.reduce((x, y) => x + (y - k) ** 2, 0) / (n - 1) / n)];
}
function play() {
  const e = ed, turn = e.turn, ok = () => ed === e && e.turn === turn;
  if (trouble(e.model)) { e.result = null; return drawStatus(); }
  const run = async () => {
    try {
      const one = async (m, lag, detail) => { const [x] = await call('/api/eval', {items: [pack(m)], lag, rolls: 300, detail}); if (x.error) throw Object.assign(new Error(explain(x.error)), {limit: limitOf(x.error)}); return x; };
      const x = await one(e.model, e.lag, true);
      if (!ok()) return;
      const m = pack(e.model);
      e.error = '';
      e.limit = null;
      e.result = {...x, model: m, vs: null};
      if (!trouble(e.base) && !sameModel(e.model, e.base)) {
        const key = e.lag + '';
        if (e.each?.key !== key || e.each.base !== e.base) e.each = {key, base: e.base, v: (await one(e.base, e.lag, false).catch(() => null))?.each};
        if (ok() && e.each.v) e.result.vs = versus(x.each, e.each.v);
      }
    } catch (err) {
      if (!ok()) return;
      e.error = err.message;
      e.limit = err.limit;
      e.result = null;
    }
    if (!ok()) return;
    e.busy = null;
    if ($('status')) { drawStatus(); drawResult(); }
  };
  e.busy = run();
  drawStatus();
  return e.busy;
}

async function saveTeam(copy) {
  clearTimeout(waiting);
  // the number is saved with the team, so wait for it
  if (!trouble(ed.model) && (ed.busy || !ed.result || !sameModel(ed.result.model, ed.model))) await (ed.busy || play());
  const e = ed, r = e.result, name = (e.name.trim() || (e.model.heroes[0] ? hero(e.model.heroes[0].key).name : T('New team'))) + (copy && e.name === e.was ? T(', copy') : '');
  const {id} = await call('/api/save', {id: copy || e.id === 'new' ? null : e.id, name, model: pack(e.model), rating: r && 2 * r.whole >= r.each.length ? {mean: r.mean, se: r.se, lag: e.lag} : null});
  localStorage.removeItem(draftKey(e.id));
  ed = null;
  await loadOwn();
  say(T('Saved.'));
  go(e.model.heroes.length ? `#own/${squadId(e.model.heroes.map(x => x.key))}/${encodeURIComponent(id)}` : '#own');
}

/** Search from the team as it is now. Without a playable rotation it is saved first, and the found one goes right into it. */
/** Fit artifacts from the inventory to the version on the screen. */
function pickEdited() {
  const e = ed;
  pickDialog({m: pack(e.model), lag: e.lag, detail: e.result?.detail, use: list => { if (ed === e) change(m => { for (const x of list) Object.assign(m.heroes.find(y => y.key === x.key), {own: x.own, sets: x.sets}); }); }});
}
function searchEdited() {
  const e = ed, name = e.name.trim() || hero(e.model.heroes[0].key).name, empty = !!trouble(e.model), here = empty && (e.id === 'new' || !!trouble(e.base));
  searchDialog({model: pack(e.model), name, lag: e.lag, here, into: async () => {
    if (e.id !== 'new' && !(e.id === ed?.id && dirty())) return e.id;
    clearTimeout(waiting);
    const {id} = await call('/api/save', {id: e.id === 'new' ? null : e.id, name, model: pack(e.model), rating: null});
    localStorage.removeItem(draftKey(e.id));
    ed = null;
    await loadOwn();
    return id;
  }});
}

// ---------------------------------------------------------------------------------------------
// The window for choosing

/** A dialog. A press that starts inside never closes it, and leaving the page does. */
function dialog(...kids) {
  let d = $('dialog');
  if (!d) {
    document.body.append(d = h('dialog', {id: 'dialog'}));
    const beyond = e => { const r = d.getBoundingClientRect(); return e.target === d && (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom); };
    let outside = false;
    d.addEventListener('pointerdown', e => { outside = beyond(e); });
    d.addEventListener('click', e => { if (outside && beyond(e)) shut(); });
    addEventListener('hashchange', () => { d.back = null; d.close(); });
    d.addEventListener('cancel', e => { if (e.target === d) { e.preventDefault(); shut(); } });
    d.addEventListener('close', () => { document.body.append($('tip')); d.about = null; if (behind) { behind = false; route(); } });
  }
  Object.assign(d, {className: '', back: null, about: null});
  // the message stays within reach: everything outside an open dialog cannot be pressed
  const tip = $('tip');
  $('hint')?.remove();
  d.replaceChildren(...kids.flat(9).filter(Boolean), tip);
  if (!d.open) d.showModal();
}
/** The page behind the dialog is out of date and is redrawn when it closes. */
let behind = false;
/** Close the dialog, or go back to the one it was opened from: `back` is set by whoever opened it. */
const shut = () => { const d = $('dialog'), back = d.back; d.back = null; if (back) back(); else d.close(); };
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
  const q = inSquad(k), s = squads.filter(s => s.heroes.includes(q)).sort((a, b) => peak(b).mean - peak(a).mean)[0];
  if (s) {
    const d = await squad(s.id), c = d.calcs.filter(c => c.energy === 'usual').sort((a, b) => levelKey(a.level).length - levelKey(b.level).length || b.mean - a.mean)[0], x = c?.heroes.find(x => x.key === k);
    if (x) return clone(x);
  }
  const w = meta.weapons.find(w => w.class === pick[k].class);
  const x = {key: k, cons: hero(k).cons || 0, talents: [10, 10, 10], weapon: w.key, refine: w.refine, params: clone(w.params), sets: [], sands: 'atk%', goblet: 'atk%', circlet: 'cd', free: Array(10).fill(0)};
  for (const s of ['cr', 'cd', 'atk%', 'er']) { const i = meta.subs.indexOf(s); x.free[i] = Math.min(room(x, i), ROLLS - x.free.reduce((a, b) => a + b)); }
  return x;
}
/** Free rolls that fit in one stat: two for every artifact whose main stat is another. */
const room = (x, i) => 2 * ['hp', 'atk', x.sands, x.goblet, x.circlet].filter(k => k !== meta.subs[i]).length;

function chooseHero(n) {
  const keys = ed.model.heroes.map(x => x.key), now = keys[n], rest = keys.filter(k => k !== now), e = ed;
  heroGrid(now ? T('Replace {0}', hero(now).name) : T('Add a character'), {now, mineFirst: true, note: now ? T('The new character takes over the turns. Their gear is their best build in the Base.') : T('The gear is their best build in the Base; you can change it.'),
    list: meta.heroes.map(x => ({...hero(x.key), key: x.key, name: hero(x.key).name + twin(x.key)})), off: k => rest.includes(k) ? T('already on the team') : !clash(rest) && clash([...rest, k]) ? T('unsupported reaction') : '',
    on: guard(async k => {
      shut();
      if (k === now) return;
      const x = await gearFor(k);
      if (ed !== e) return;
      change(m => { if (now) { m.heroes[n] = x; handOver(m, now, k); } else m.heroes.push(x); });
    })});
}
const edit1 = (k, f, tag, redraw) => change(m => { const x = m.heroes.find(x => x.key === k); f(x); x.free = x.free.map((r, i) => Math.min(r, room(x, i))); }, tag, redraw);
function chooseWeapon(x) {
  armGrid(T('Weapon'), {cls: hero(x.key).weapon, now: x.weapon, list: meta.weapons.filter(w => w.class === pick[x.key].class).map(w => ({...w, ...arms[w.key]})),
    on: k => { shut(); if (k !== x.weapon) edit1(x.key, x => Object.assign(x, {weapon: k, refine: pick[k].refine, params: clone(pick[k].params), arm: undefined})); }});
}
function chooseSets(x) {
  choose({title: T('Artifact sets'), note: T('One set is four pieces, two sets are two pieces each.'), most: 2, chosen: x.sets.map(p => p.key), list: [...meta.sets].sort((a, b) => a.name.localeCompare(b.name, lang)).map(s => ({key: s.key, name: s.name, words: words(s), node: suitFace(s.key)})),
    done: v => edit1(x.key, x => { if (v.join() !== x.sets.map(p => p.key).join()) x.sets = v.map(key => ({key, count: v.length === 1 ? 4 : 2})); })});
}
function importConfig() {
  const area = h('textarea', {rows: 10, spellcheck: 'false', 'aria-label': T('gcsim config')}), e = ed;
  dialog(h('h2', {}, T('Paste a gcsim config')), empty(T('It replaces the team and the rotation in the editor. You can undo this.')), area,
    h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: guard(async () => { const v = await call('/api/parse', {text: area.value}); shut(); if (ed === e) change(m => Object.assign(m, unpack(v))); })}, T('Open')), h('button', {type: 'button', onclick: shut}, T('Cancel'))));
  area.focus();
}

// ---------------------------------------------------------------------------------------------
// The page

let apart = false; // six separate fields even if rounds 2–6 are equal
let openStats = new Set();

function heroCard(x, n) {
  const keys = ed.model.heroes.map(y => y.key), id = s => `ed-${x.key}-${s}`, worn = wornBy('artifacts', x.key), sum = x.free.reduce((a, b) => a + b);
  const sel = (s, label, list, now, put) => h('label', {}, h('span', {}, label), h('select', {id: id(s), onchange: e => edit1(x.key, y => put(y, e.target.value))}, list.map(([v, t]) => h('option', {value: v, selected: String(v) === String(now)}, t))));
  const upTo = (a, b, f = String) => Array.from({length: b - a + 1}, (_, i) => [a + i, f(a + i)]), main = (s, label) => sel(s, label, meta[s].map(k => [k, stat(k)]), x[s], (y, v) => { y[s] = v; });
  const more = h('details', {open: openStats.has(x.key), ontoggle: e => { if (e.target.open) openStats.add(x.key); else openStats.delete(x.key); }}, h('summary', {}, T('Free rolls'), h('span', {class: sum === ROLLS ? 'dim' : 'warn'}, ' ' + T('{0} of {1}', sum, ROLLS))),
    h('div', {class: 'subs'}, meta.subs.map((k, i) => h('div', {class: x.free[i] ? '' : 'dim'}, h('span', {}, stat(k)),
      h('button', {id: id('less' + i), 'aria-label': T('{0}: fewer', stat(k)), disabled: !x.free[i], onclick: () => edit1(x.key, y => { y.free[i]--; }, id('rolls'))}, '−'), h('b', {class: 'num'}, x.free[i]),
      h('button', {id: id('more' + i), 'aria-label': T('{0}: more', stat(k)), disabled: x.free[i] >= room(x, i) || sum >= ROLLS, onclick: () => edit1(x.key, y => { y.free[i]++; }, id('rolls'))}, '+')))));
  const level = (part, label, tops) => { const now = (x[part] || [90, 90]).join('/'), list = [...tops, '90/90', ...CAPS.slice(0, -1).flatMap((c, i) => [`${c}/${CAPS[i + 1]}`, `${c}/${c}`]).reverse()]; return sel(part, label, [...list.includes(now) ? [] : [now], ...list].map(v => [v, v]), now, (y, v) => setLevel(y, part, v.split('/').map(Number))); };
  const kind = (n, on, f) => h('button', {id: id(on ? 'real' : 'standard'), 'aria-pressed': String(on === !!x.own), onclick: () => { if (on !== !!x.own) edit1(x.key, f); }}, n);
  const unknown = names => names.length && say(T('The simulator does not know this set yet, its bonus is not counted: {0}.', names.join(', ')));
  const stats = h('details', {open: openStats.has(x.key), ontoggle: e => { if (e.target.open) openStats.add(x.key); else openStats.delete(x.key); }}, h('summary', {}, T('Stats from artifacts')), kv(ownStats(x.own || {})));
  return h('section', {class: 'card gear', style: tint(x.key, keys)}, h('div', {class: 'cap'}, face(x.key), h('h3', {}, hero(x.key).name + twin(x.key))),
    h('div', {class: 'fields'},
      (mineHero(x.key) || worn.length > 0 || wornBy('weapons', x.key).length > 0) && h('button', {id: id('mine'), title: T('Level, constellation, talents, weapon and artifacts from the game, with their real stats.'), onclick: () => { let left; change(m => { left = wearMine(m.heroes.find(y => y.key === x.key)); }); if (left.weapon.length) say(T('The simulator does not know {0} yet, so the weapon is left as it was.', left.weapon[0]) + (left.sets.length ? ' ' + T('Sets without a bonus: {0}.', left.sets.join(', ')) : '')); else unknown(left.sets); }}, T('Use my build')),
      h('div', {class: 'row pair'}, h('button', {id: id('swap'), onclick: () => chooseHero(n)}, T('Replace')), h('button', {id: id('drop'), 'aria-label': T('Remove {0}', hero(x.key).name), onclick: () => change(m => { m.heroes.splice(n, 1); })}, T('Remove'))),
      h('div', {class: 'trio duo'}, level('level', T('Level'), ['100/100', '95/95']), sel('cons', T('Constellation'), upTo(0, 6, k => T('C{0}', k)), x.cons, (y, v) => { y.cons = +v; })),
      h('div', {class: 'trio'}, [T('Attack'), T('Skill'), T('Burst')].map((t, i) => sel('t' + i, t, upTo(1, 10), x.talents[i], (y, v) => { y.talents[i] = +v; }))),
      h('button', {id: id('weapon'), class: 'wide', onclick: () => chooseWeapon(x)}, arm(x.weapon), h('span', {}, weapon(x.weapon).name)),
      h('div', {class: 'trio duo'}, level('arm', T('Weapon level'), []), sel('refine', T('Refinement'), upTo(1, 5, k => 'R' + k), x.refine, (y, v) => { y.refine = +v; })),
      h('button', {id: id('sets'), class: 'wide', onclick: () => chooseSets(x)}, h('span', {}, setsName(x))),
      x.sets.length === 1 && h('div', {class: 'trio'}, sel('count', T('Set pieces'), [[4, '4'], [2, '2']], x.sets[0].count, (y, v) => { y.sets[0].count = +v; })),
      (x.own || worn.length > 0) && h('div', {class: 'seg', role: 'group', 'aria-label': T('Artifacts')}, kind(T('Standard'), false, y => { delete y.own; }), kind(T('Mine'), true, y => { if (worn.length) unknown(wearArtifacts(y, worn)); })),
      ...x.own ? [stats] : [h('div', {class: 'trio mains'}, main('sands', T('Sands')), main('goblet', T('Goblet')), main('circlet', T('Circlet'))), more]));
}

/** One text field for rounds `from`–`to`, with the turns shown above it and buttons that add to it. */
function roundField(from, to) {
  const keys = ed.model.heroes.map(x => x.key), id = 'ed-round' + from, view = h('div', {class: 'turns'}), mark = h('span', {class: 'dim small'});
  const show = () => {
    const c = ed.model.circles[from], twin = from > 0 && from === to && c.trim() ? ed.model.circles.findIndex((x, i) => i < from && x.trim() === c.trim()) : -1;
    view.replaceChildren(...c.trim() ? shown(c, keys).flat() : [empty(T('No turns yet.'))]);
    mark.textContent = twin >= 0 ? T('same as round {0}', twin + 1) : '';
  };
  const area = h('textarea', {id, rows: 3, spellcheck: 'false', autocapitalize: 'off', 'aria-label': T('Rotation text'), value: ed.model.circles[from], oninput: () => { change(m => { for (let i = from; i <= to; i++) m.circles[i] = area.value.replace(/\n/g, ' '); }, id, false); show(); }});
  // insert as if typed, so that the field's own undo knows about it
  const put = (at, text) => { area.focus(); area.setSelectionRange(at, at); if (!document.execCommand('insertText', false, text)) { area.setRangeText(text, at, at, 'end'); area.dispatchEvent(new Event('input')); } };
  const end = () => { const i = area.value.indexOf(';', area.selectionStart); return i < 0 ? area.value.trimEnd().length : i; };
  const act = a => { const i = end(), own = area.value.slice(area.value.lastIndexOf(';', i - 1) + 1, i).trim(); if (own) put(i, (own.includes(' ') ? ', ' : ' ') + a); else say(T('Add a character first.')); };
  const who = k => { const i = end(); put(i, (area.value.slice(0, i).trim() ? '; ' : '') + k); };
  show();
  return h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h3', {}, from === to ? T('Round {0}', from + 1) : T('Rounds {0}–{1}', from + 1, to + 1), ' ', mark),
    from === to && from < 5 && h('button', {id: id + '-down', onclick: () => change(m => { for (let i = from + 1; i < 6; i++) m.circles[i] = m.circles[from]; })}, T('Copy to the rounds below'))), view, area,
  h('div', {class: 'row tools', role: 'group', 'aria-label': T('Add to the text')}, keys.map(k => h('button', {type: 'button', style: tint(k, keys), class: 'elem', onclick: () => who(k)}, '+ ' + hero(k).name)),
    [['skill', 'E'], ['skill[hold=1]', 'E↓'], ['burst', 'Q'], ['burst?', 'Q?'], ['attack:3', T('N') + 3], ['attack:5', T('N') + 5], ['charge', T('C')], ['dash', T('D')], ['jump', T('J')], ['walk', T('W')]].map(([a, t]) => h('button', {type: 'button', class: 'key', title: sign(a)[1], 'aria-label': sign(a)[1], onclick: () => act(a)}, t))));
}

function pageEdit(id) {
  id = decodeURIComponent(id || 'new');
  if (id !== 'new' && !own.some(x => x.id === id)) return [h('h1', {}, T('No such team')), h('a', {href: '#own'}, T('My teams'))];
  openEditor(id);
  const back = id === 'new' ? '#own' : `#own/${squadId(own.find(x => x.id === id).heroes)}/${encodeURIComponent(id)}`;
  if (!ed.result && !ed.busy) { clearTimeout(waiting); waiting = setTimeout(play, 0); }
  return [
    h('div', {class: 'row'}, h('a', {class: 'btn', href: back, 'aria-label': T('Back to My teams')}, '←'), h('h1', {}, id === 'new' ? T('New team') : T('Edit the team')),
      h('input', {id: 'ed-name', class: 'title', 'aria-label': T('Team name'), placeholder: T('Team name'), maxlength: 120, value: ed.name, oninput: e => { ed.name = e.target.value; keepDraft(); drawStatus(); }})),
    h('div', {id: 'status', class: 'card status'}), h('div', {id: 'editor', class: 'stack'}), h('div', {id: 'result'}),
  ];
}
/** After the page is in place, and after every change that is not typing. Focus stays where it was. */
function drawEditor() {
  if (!$('editor')) return;
  const was = document.activeElement?.id, m = ed.model, [first, ...rest] = m.circles, twin = !apart && rest.every(c => c === rest[0]);
  const mode = (n, on, f) => h('button', {id: 'ed-mode' + n, 'aria-pressed': String(on), onclick: f}, n);
  $('editor').replaceChildren(...[
    h('div', {class: 'split' + (m.heroes.length ? '' : ' one')}, h('div', {class: 'gears'}, m.heroes.map(heroCard), m.heroes.length < SLOTS && h('button', {id: 'ed-add', class: 'card add', onclick: () => chooseHero(m.heroes.length)}, h('b', {}, '+'), T('Add a character'))),
      m.heroes.length > 0 && h('div', {class: 'stack'}, h('div', {class: 'row spread'}, h('h2', {}, T('Rotation')), h('div', {class: 'seg', role: 'group', 'aria-label': T('Rounds')},
      mode(T('First and the rest'), twin, () => { apart = false; change(m => { for (let i = 2; i < 6; i++) m.circles[i] = m.circles[1]; }); drawEditor(); }), mode(T('All six'), !twin, () => { apart = true; drawEditor(); }))),
      twin ? [roundField(0, 0), roundField(1, 5)] : m.circles.map((_, i) => roundField(i, i)),
      h('details', {class: 'card'}, h('summary', {}, T('How to write a round')), h('p', {}, T('Turns are separated by semicolons, actions of one turn by commas: '), h('code', {}, 'yaemiko skill, skill; danica burst; anastasya skill[hold=1], attack:3, burst')),
      h('p', {}, h('code', {}, 'burst?'), T(' is a burst only if it is ready, '), h('code', {}, 'attack:5'), T(' five normal attacks, '), h('code', {}, 'wait(20)'), T(' a pause of 20 frames.')),
      h('p', {}, T('In every round each character must use a skill or a burst at least once.')))))].flat().filter(Boolean));
  drawStatus();
  drawResult();
  if (was) $(was)?.focus();
}
function drawStatus() {
  if (!$('status')) return;
  const e = ed, no = trouble(e.model), r = !no && e.result, whole = r && 2 * r.whole >= r.each.length, old = r && !sameModel(r.model, e.model), d = dirty(), was = document.activeElement?.id;
  const vs = whole && !old && r.vs, kind = vs && (vs[0] > vs[1] ? 'good' : vs[0] < -vs[1] ? 'bad' : 'dim');
  const notes = r && !old ? [r.whole < r.each.length && T('Not all six rounds were completed in {0} of {1} fights, most likely for lack of energy.', r.each.length - r.whole, r.each.length), r.skipped > 0 && T('In {0} of {1} fights some action could not be played and was skipped.', r.skipped, r.each.length)].filter(Boolean) : [];
  const fix = guard(async f => { const g = await f(clone(e.model)); if (ed === e) change(typeof g === 'function' ? g : f); });
  $('status').replaceChildren(...[
    h('div', {class: 'row spread'},
      h('div', {class: 'row', 'aria-live': 'polite'}, h('b', {class: 'dps' + (old || e.busy && r ? ' old' : '')}, r ? whole ? int(r.mean) : T('unplayable') : '—'), h('span', {class: 'dim num'}, whole ? `± ${int(r.se)} DPS` : !r && 'DPS'),
        vs && h('span', {class: 'num ' + kind, title: T('Compared with the saved version in the same fights')}, (vs[0] > 0 ? '+' : '') + pct(vs[0])), (e.busy || old) && h('span', {class: 'dim small'}, T('Calculating…'))),
      h('div', {class: 'row'},
        h('button', {id: 'ed-undo', disabled: !e.past.length, onclick: undo}, T('Undo')), h('button', {id: 'ed-redo', disabled: !e.next.length, onclick: redo}, T('Redo')),
        h('button', {id: 'ed-save', class: 'main', disabled: !d || !e.model.heroes.length, onclick: guard(() => saveTeam(false))}, T('Save')))),
    h('div', {class: 'row strip'},
      h('label', {}, T('Energy'), h('select', {id: 'ed-dry', onchange: x => change(m => { m.dry = x.target.value === '1'; })}, [T('normal'), T('ignored')].map((t, i) => h('option', {value: i, selected: +e.model.dry === i}, t)))),
      h('label', {}, T('Input delay'), h('select', {id: 'ed-lag', onchange: x => { e.lag = LAGS[x.target.value]; e.result = null; touched(false); }}, LAGS.map((l, i) => h('option', {value: i, selected: l + '' === e.lag + ''}, l[1] ? T('{0}–{1} frames', ...l) : T('none'))))),
      e.id !== 'new' && h('button', {id: 'ed-copy', onclick: guard(() => saveTeam(true))}, T('Save as a copy')), !no && h('button', {id: 'ed-search', onclick: searchEdited}, T('Find a better rotation')), !no && !e.error && mine.artifacts.length > 0 && h('button', {id: 'ed-pick', onclick: pickEdited}, T('Pick my artifacts')), h('button', {id: 'ed-import', onclick: importConfig}, T('Paste a config')),
      d && h('button', {id: 'ed-reset', onclick: () => { e.name = e.was; e.lag = e.wasLag; $('ed-name').value = e.name; change(m => { for (const k in m) delete m[k]; Object.assign(m, clone(e.base)); }); touched(true); }}, T('Discard changes')),
      d && h('span', {class: 'dim small'}, T('Unsaved, kept in this browser'))),
    no && h('div', {class: 'note'}, h('span', {}, no.text), h('span', {class: 'row'}, no.fixes.map(([t, f], i) => h('button', {id: 'ed-fix' + i, onclick: () => fix(f)}, t)), !unfit(e.model) && h('button', {id: 'ed-search', onclick: searchEdited}, T('Search for a rotation')))),
    !no && e.error && h('div', {class: 'note'}, h('span', {}, e.error), e.limit && e.model.heroes.some(x => x.key === e.limit[0] && x.cons > e.limit[1]) && h('button', {id: 'ed-fix0', onclick: () => edit1(e.limit[0], x => { x.cons = e.limit[1]; })}, T('Calculate with C{0}', e.limit[1]))), ...notes.map(t => h('div', {class: 'note'}, t))].filter(Boolean));
  if (was?.startsWith('ed-') && document.activeElement?.id !== was) $(was)?.focus();
}
/** The timeline of the last calculated version. */
function drawResult() {
  if (!$('result')) return;
  const r = !trouble(ed.model) && ed.result;
  $('result').replaceChildren(...r && r.detail ? [h('section', {class: 'card'}, h('h2', {}, T('Round timeline')), timeline(r.model, r.detail, 2 * r.whole >= r.each.length ? r.mean : null, null, async () => r.each))] : []);
}
addEventListener('keydown', e => {
  if (!$('editor') || $('dialog')?.open || !(e.ctrlKey || e.metaKey) || e.altKey || e.target.matches('textarea,input')) return;
  const k = e.code === 'KeyZ' ? e.shiftKey ? redo : undo : e.code === 'KeyY' ? redo : null;
  if (k) { e.preventDefault(); k(); }
});
