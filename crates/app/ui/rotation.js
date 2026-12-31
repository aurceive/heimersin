'use strict';
// Writing a rotation: turns with portraits and keys, the ways to begin, laid out after Stellar Optimizer
// (docs/interface.md). The gcsl text of a round stays the only thing that is stored. Loaded before edit.js, whose model it changes.

const KEYBOARD = [['skill', 'E', 'KeyE'], ['skill[hold=1]', 'E↓', ''], ['burst', 'Q', 'KeyQ'], ['burst?', 'Q?', ''], ['attack', 'N', 'KeyN'], ['charge', 'C', 'KeyC'], ['dash', 'D', 'KeyD'], ['jump', 'J', 'KeyJ'], ['walk', 'W', 'KeyW']];
// Only for those who can: the plunge of Kazuha after his skill, the charged attack of Nefer that waits for dew
const ONLY = {nefer: [['charge[hold=150]', 'C↓', '']], kaedeharakazuha: [['high_plunge', 'P', 'KeyP']]};
const keyboard = who => [...KEYBOARD, ...who.flatMap(k => ONLY[k] || [])];
// What a round is shown as: any of the three, at least one. They are three looks at the same gcsl text.
const LOOKS = [['blocks', 'Blocks'], ['stellar', 'Short'], ['gcsl', 'gcsl']];
let looks = LOOKS.map(x => x[0]).filter(k => (localStorage.getItem('rotation:looks') ?? 'blocks,stellar').split(',').includes(k));
if (!looks.length) looks = ['blocks', 'stellar'];
/** The switches of the three looks, for the bar above the rounds. */
const looksBar = (redraw = drawEditor) => h('div', {class: 'toggles', role: 'group', 'aria-label': T('Show the rotation as')}, LOOKS.map(([k, name]) => h('button', {type: 'button', id: 'ed-look-' + k, 'aria-pressed': String(looks.includes(k)), onclick: () => {
  if (looks.length === 1 && looks[0] === k) return say(T('At least one stays on.'));
  looks = LOOKS.map(x => x[0]).filter(x => looks.includes(x) !== (x === k));
  localStorage.setItem('rotation:looks', looks.join());
  redraw();
}}, T(name))));

/** Copy a round as text in the short notation. */
const copyRotation = (rounds, keys) => guard(async () => {
  if (!restSame(rounds)) throw new Error(T('Rounds 2–6 differ here, and the text of a rotation has only the first round and the rest. Copy the gcsim config instead.'));
  const s = rotationText(rounds, keys);
  if (s === null) throw new Error(T('This round has something that the short notation has no words for, so it is written only in gcsl.'));
  await navigator.clipboard.writeText(s);
  say(T('The rotation is copied in the short notation.'));
})();
const copyRound = s => guard(async () => { await navigator.clipboard.writeText(s); say(T('The round is copied in the short notation.')); })();
/** Copy the rotation the way Stellar Optimizer understands it. If something had to be written differently or in two texts, a window says so first. */
const copyForStellar = (rounds, keys) => guard(async () => {
  const none = rounds.findIndex(c => !c.trim());
  if (none >= 0) throw new Error(T('Nothing is copied: round {0} is empty.', none + 1));
  const {texts, notes, lost} = forStellar(rounds, keys);
  if (lost) throw new Error(T('Nothing is copied: Stellar Optimizer has no words for “{0}”.', lost));
  if (texts.length === 1 && !notes.length) { await navigator.clipboard.writeText(texts[0]); return say(T('The rotation is copied for Stellar Optimizer.')); }
  const names = texts.length > 1 ? [T('First rotation'), T('The rotation there')] : [T('The rotation there')];
  dialog(dialogHead(T('For Stellar Optimizer')), h('p', {class: 'dim'}, notes.length ? T('Some of this is written differently there. The text was not tried in Stellar Optimizer itself.') : T('The first rotation has a field of its own there, so there are two texts.')), notes.length > 0 && h('ul', {class: 'notes small'}, notes.map(s => h('li', {}, s))),
    texts.map((s, i) => h('div', {class: 'stack'}, h('div', {class: 'look-head'}, h('b', {}, names[i]), h('button', {type: 'button', id: 'for-stellar-' + i, class: i ? '' : 'main', onclick: guard(async () => { await navigator.clipboard.writeText(s); say(T('The text is copied.')); })}, icon('copy'), T('Copy'))), texts.length > 1 && !i && h('p', {class: 'dim small'}, T('Its field is “First rotation only”.')), h('textarea', {rows: 3, readonly: true, spellcheck: 'false', 'aria-label': names[i]}, s))));
  $('for-stellar-0').focus();
})();
/** The name of a text look and what can be done with the text. */
const lookHead = (name, ...tools) => h('div', {class: 'look-head'}, h('span', {class: 'dim small'}, name), tools);
const copyTool = (id, text) => tool('copy', T('Copy the round in the short notation'), () => copyRound(text()), {id});

const spots = {}; // the turn that new actions go to, by field: a path in the tree; the last turn if there is none
const written = {}; // {stamp, starts, texts, notes}: Stellar texts as they were typed, by rotation; good while the rounds are still what was read from them

/** An action in parts: `burst?`, `attack:3`, `skill[hold=1]`, `burst?1` with the wait in `time`, `attack(1+4):3` or `burst?(.nilou.skill.cd > 30)`
    with a condition in `gate`: the rounds or a cooldown that lasts. "?" asks if it is ready, the brackets ask for the rest. */
const partsOf = a => { const [, w, p, soft, time = '', gate = '', n] = a.match(/^(\w+)(?:\[(.*?)\])?(?:(\?)([\d.]+f?)?)?(?:\(([^)]*)\))?(?::(\d+))?$/) || []; return w && {w, p, soft: !!soft, time, gate, n: +n || 1}; };
const joinParts = x => x.w + (x.p ? `[${x.p}]` : '') + (x.soft ? '?' + (x.time || '') : '') + (x.gate ? `(${x.gate})` : '') + (x.n > 1 || x.w === 'attack' ? ':' + x.n : '');
const moved = (v, i, to) => { v.splice(to, 0, ...v.splice(i, 1)); };

/** The list and the place that a path such as `2` or `3.then.0` leads to; a path to a branch leads to its end. */
function placeOf(tree, path) {
  let list = tree;
  const p = String(path).split('.');
  for (let j = 0; j < p.length; j += 2) {
    const x = list[p[j]];
    if (!x) return null;
    if (j + 1 >= p.length) return {list, i: +p[j], node: x};
    if (!x[p[j + 1]]) return null;
    list = x[p[j + 1]];
  }
  return {list, i: list.length, node: null};
}
function pathOf(tree, node, at = '') {
  for (const [i, x] of tree.entries()) {
    if (x === node) return at + i;
    for (const b of branchesOf(x)) { const p = x[b] === node ? `${at}${i}.${b}` : pathOf(x[b], node, `${at}${i}.${b}.`); if (p) return p; }
  }
}

const SACRIFICIAL = /^sacrificial(fragments|sword|bow|greatsword)$/;
/** How long a sacrificial weapon rests after it resets a skill, s. */
const resetPause = r => r >= 4 ? 19 - (r - 4) * 3 : 34 - r * 4;
/** The conditions offered for a character, and for whoever holds a sacrificial weapon: [text, what goes into the round]. */
function offers(k) {
  const name = character(k).name, choice = when => ({when, then: [], els: []});
  return [[T('If the skill of {0} is off cooldown', name), choice(`.${k}.skill.cd == 0`)], [T('If the burst of {0} is ready', name), choice(`.${k}.burst.ready`)],
    ...ed.model.characters.filter(x => SACRIFICIAL.test(x.weapon)).map(x => [T('If Sacrificial has reset the skill of {0} in the last {1} s', character(x.key).name, resetPause(x.refine)), choice(`.${x.key}.status.sacrificial-cd > 0`)]),
    ...k === 'yumemizukimizuki' ? [[T('Stay in the stance until the skill is off cooldown or the stance ends'), {loop: `.${k}.status.dreamdrifter-state > 0 && .${k}.skill.cd > 0`, body: [{wait: 1}]}]] : [],
    [T('Wait until the skill of {0} is off cooldown', name), {loop: `.${k}.skill.cd > 0`, body: [{wait: 1}]}]];
}
/** A condition in words if it is one of the common ones, or as it is written. */
function condition(c, characters = ed.model.characters) {
  const {time: wait, gate, who: whose, w: kind} = readyOf(c) || {}, only = roundsOf(c);
  if (only) return h('span', {}, only === 'odd' ? T('the round is odd') : only === 'even' ? T('the round is even') : T('the round is {0}', only.replaceAll('+', ', ')));
  if (restOf(c)) return h('span', {}, restInWords(restOf(c)));
  if (gate) return h('span', {}, condition(`.${whose}.${kind}.ready`, characters), ', ', gateInWords(gate));
  if (wait) return h('span', {}, condition(c.split('?')[0], characters), ', ', T('waiting up to {0} s', secondsOf(wait)));
  const [, who, rest] = /^\.(\w+)(\..+)$/.exec(c) || [], k = who && real(who), x = characters.find(y => y.key === k), name = k && character(k).name;
  const text = !x ? '' : rest === '.skill.cd == 0' ? T('the skill of {0} is off cooldown', name) : rest === '.skill.cd > 0' ? T('the skill of {0} is on cooldown', name) : /^\.(skill|burst)\.ready$/.test(rest) ? T(rest === '.burst.ready' ? 'the burst of {0} is ready' : 'the skill of {0} is ready', name)
    : rest === '.status.sacrificial-cd > 0' ? T('Sacrificial has reset the skill of {0} in the last {1} s', name, resetPause(x.refine)) : /^\.status\.dreamdrifter-state > 0 && \.\w+\.skill\.cd > 0$/.test(rest) ? T('{0} is in the stance and the skill is on cooldown', name) : '';
  return text ? h('span', {}, text) : h('code', {}, c);
}
/** Ask for one line of text; `done` returns what is wrong with it, if anything. */
function askLine(title, value, note, done) {
  const bad = h('p', {class: 'warn', role: 'alert', hidden: true}), input = h('input', {value, spellcheck: 'false', autocapitalize: 'off', 'aria-label': title}), go = e => { e.preventDefault(); const w = done(input.value.trim()); bad.hidden = !w; if (w) bad.textContent = w; else shut(); };
  dialog(dialogHead(title), note, h('form', {class: 'row', onsubmit: go}, input, h('button', {type: 'submit', class: 'main'}, T('Done'))), bad);
  input.select();
}
const askCondition = (title, value, use) => askLine(title, value, h('p', {class: 'dim'}, T('A gcsl condition, for example: '), h('code', {}, '.mizuki.skill.cd == 0'), ', ', h('code', {}, '.bennett.burst.ready && .xiangling.energy > 40'), ' ', h('button', {type: 'button', id: 'ask-guide', onclick: () => { const now = $('dialog').querySelector('input').value, again = v => askCondition(title, v, use); openGuide('ask', {use: c => again(now && now !== value ? `${now} ${c}` : c), back: () => again(now)}); }}, icon('rows'), T('What a condition can ask'))),
  c => { const v = treeOf(`if ${c} { }`); if (!c || v?.length !== 1 || v[0].when !== c) return T('This is not a condition.'); use(c); });
const askPause = (f, use) => askLine(T('Pause, frames'), f, h('p', {class: 'dim'}, T('60 frames are one second.')), s => { if (!/^\d+$/.test(s) || +s < 1 || +s > 3600) return T('Write a whole number from 1 to 3600.'); use(+s); });

const askWait = (time, use) => askLine(T('Wait at most, seconds'), String(secondsOf(time)), h('p', {class: 'dim'}, T('It is played as soon as it is ready. If it is not ready by then, it is skipped.')), s => { const f = Math.round(+s.replace(',', '.') * 60); if (!(f >= 1 && f <= 3600)) return T('Write a number up to 60.'); use(timeOf(f)); });

/** A cooldown that has to last longer, in words. */
const restInWords = ({who, w, f}) => T(w === 'skill' ? 'the skill of {0} is on cooldown for more than {1} s' : 'the burst of {0} is on cooldown for more than {1} s', character(who).name, secondsOf(f + 'f'));
/** What else an action under "ready" asks for, in words: a cooldown that lasts or the number of the round. */
const gateInWords = g => isRounds(g) ? g === 'odd' ? T('in odd rounds') : g === 'even' ? T('in even rounds') : g.length === 1 ? T('in round {0}', g) : T('in rounds {0}', g.replaceAll('+', ', ')) : restInWords(restOf(g));
/** Ask in which rounds something is played. */
function askRounds(now, use) {
  const on = new Set(roundsIn(now)), bad = h('p', {class: 'warn', role: 'alert', hidden: true}, T('Choose from one to five rounds.')), box = h('div', {class: 'toggles', role: 'group', 'aria-label': T('Rounds')});
  const draw = () => box.replaceChildren(...[1, 2, 3, 4, 5, 6].map(n => h('button', {type: 'button', id: 'ask-round' + n, 'aria-pressed': String(on.has(n)), 'aria-label': T('Round {0}', n), onclick: () => { if (!on.delete(n)) on.add(n); draw(); $('ask-round' + n).focus(); }}, n)));
  const take = t => { on.clear(); for (const n of roundsIn(t)) on.add(n); draw(); }, go = e => { e.preventDefault(); bad.hidden = on.size > 0 && on.size < 6; if (!bad.hidden) return; shut(); use(roundsNamed(on)); };
  draw();
  dialog(dialogHead(T('Only in some rounds')), h('form', {class: 'stack', onsubmit: go}, box, h('div', {class: 'row'}, [['odd', 'Odd'], ['even', 'Even'], ['1+4', 'Every 3rd']].map(([t, name]) => h('button', {type: 'button', class: 'quiet small', onclick: () => take(t)}, T(name)))), h('div', {class: 'row'}, h('button', {type: 'submit', class: 'main'}, T('Done')))), bad);
  $('ask-round1').focus();
}
/** The skill or burst that comes after an action of a round, which repeats: what there may be free time before. */
function nextCast(tree, path, j) {
  const me = placeOf(tree, path).node, v = turnsIn(tree), i = v.indexOf(me), after = [...v.slice(i + 1), ...v.slice(0, i)].filter(x => x.who !== me.who);
  for (const x of after) for (const a of x.acts) { const w = partsOf(a)?.w; if (w === 'skill' || w === 'burst') return {who: x.who, w, f: 30}; }
  return {who: me.who, w: 'skill', f: 30};
}
/** Ask whose cooldown an action looks at and how much of it has to be left. */
function askRest(keys, now, use) {
  const bad = h('p', {class: 'warn', role: 'alert', hidden: true}), whose = h('select', {}, keys.flatMap(k => ['skill', 'burst'].map(w => h('option', {value: `${k}.${w}`, selected: k === now.who && w === now.w}, T(w === 'skill' ? '{0}: skill' : '{0}: burst', character(k).name))))), left = h('input', {value: String(secondsOf(now.f + 'f')), inputmode: 'decimal', autocapitalize: 'off'});
  const go = e => { e.preventDefault(); const f = Math.round(+left.value.replace(',', '.') * 60); if (!left.value.trim() || !(f >= 0 && f <= 3600)) { bad.hidden = false; bad.textContent = T('Write a number from 0 to 60.'); return; } shut(); use(`.${whose.value}.cd > ${f}`); };
  dialog(dialogHead(T('Only while another cooldown lasts')), h('p', {class: 'dim'}, T('It is played if it is ready and the other cooldown has more time left than this, so it fills time that would be spent waiting. Otherwise it is skipped. For a burst only the cooldown counts, not the energy.')),
    h('form', {class: 'row', onsubmit: go}, h('label', {class: 'row'}, T('Cooldown of'), whose), h('label', {class: 'row'}, T('More than, seconds'), left), h('button', {type: 'submit', class: 'main'}, T('Done'))), bad);
  whose.focus();
}

/** One round, or several equal ones from `from` to `to`. */
function roundField(from, to) {
  const keys = ed.model.characters.map(x => x.key), id = 'ed-round' + from, box = h('div', {class: 'turns'}), code = () => ed.model.rounds[from], tree = () => treeOf(code());
  const store = (m, s) => { for (let i = from; i <= to; i++) m.rounds[i] = s; };
  /** Change the tree. What `f` returns, a turn or a branch, is where the next actions go. */
  const put = f => change(m => { const v = treeOf(m.rounds[from]), at = f(v); if (at !== undefined) spots[id] = at && pathOf(v, at) || null; store(m, codeOf(v)); });
  /** Where new things go: the chosen turn or branch, or else the last turn. */
  const spot = v => (spots[id] != null && placeOf(v, spots[id])) || {list: v, i: v.length - 1, node: v.at(-1)};
  const drop = (v, x) => { const {list, i} = spot(v); list.splice(i + 1, 0, x); };
  const addTurn = k => put(v => { const x = {who: k, acts: []}; drop(v, x); return x; });
  const addAct = a => {
    if (a === 'charge' && character(spot(tree()).node?.who || '').weapon === 'bow') a = 'aim'; // the only charged attack of a bow
    const now = spot(tree()).node;
    if (!now?.who) return say(T('Add a character first.'));
    put(v => {
      const e = spot(v).node, last = e.acts.length && partsOf(e.acts.at(-1));
      if (a === 'attack' && last?.w === 'attack') e.acts[e.acts.length - 1] = joinParts({...last, n: last.n + 1}); else e.acts.push(a === 'attack' ? 'attack:1' : a);
    });
  };
  const back = () => put(v => {
    const {list, i, node: e} = spot(v);
    if (!e) return;
    const last = e.acts?.length && partsOf(e.acts.at(-1));
    if (last?.w === 'attack' && last.n > 1) { e.acts[e.acts.length - 1] = joinParts({...last, n: last.n - 1}); return; }
    if (e.acts?.length) { e.acts.pop(); return; }
    list.splice(i, 1);
    return list[i - 1] || null;
  });
  /** What a menu can do with anything that has a place in the round. */
  const steps = (path, list, i) => [...i > 0 ? [{icon: 'back', text: T('Move earlier'), on: () => put(v => { const p = placeOf(v, path); moved(p.list, i, i - 1); return p.node; })}] : [], ...i < list.length - 1 ? [{icon: 'next', text: T('Move later'), on: () => put(v => { const p = placeOf(v, path); moved(p.list, i, i + 1); return p.node; })}] : [],
    {icon: 'copy', text: T('Duplicate'), on: () => put(v => { const p = placeOf(v, path), x = clone(p.node); p.list.splice(i + 1, 0, x); return x; })}];
  const remove = (path, text) => ({icon: 'bin', text, bad: true, on: () => put(v => { const p = placeOf(v, path); p.list.splice(p.i, 1); return null; })});
  const turnMenu = (b, path, e, list, i) => openMenu(b, [...keys.filter(k => k !== e.who).map(k => ({face: face(k, 'round'), text: T('Give to {0}', character(k).name), on: () => put(v => { placeOf(v, path).node.who = k; })})), null, ...steps(path, list, i), remove(path, T('Remove the turn'))], {label: character(e.who).name});
  /** Move an action within its turn; the focus goes with it. */
  const stepAct = (path, j, to) => { put(v => { moved(placeOf(v, path).node.acts, j, to); }); $(`${id}-a${path}-${to}`)?.focus({preventScroll: true}); };
  /** Remove an action; the focus goes to the nearest key left, or to the card. */
  const cutAct = (path, j) => { put(v => { placeOf(v, path).node.acts.splice(j, 1); }); ($(`${id}-a${path}-${j}`) || $(`${id}-a${path}-${j - 1}`) || $(id + '-box')?.querySelector('.act') || $(id + '-box'))?.focus({preventScroll: true}); };
  const actMenu = (b, path, j, a, n) => {
    const x = partsOf(a), acts = f => put(v => { f(placeOf(v, path).node.acts); }), set = y => acts(v => { v[j] = joinParts({...x, ...y}); });
    openMenu(b, [...x?.w === 'attack' ? Array.from({length: Math.max(6, x.n)}, (_, k) => ({text: 'N' + (k + 1), now: x.n === k + 1, on: () => set({n: k + 1})})) : [],
      ...x?.w === 'skill' && (!x.p || x.p === 'hold=1') ? [{text: T('Hold the skill'), now: !!x.p, on: () => set({p: x.p ? '' : 'hold=1'})}] : [], ...placeOf(tree(), path).node.who === 'nefer' && x?.w === 'charge' && (!x.p || x.p === 'hold=150') ? [{text: T('Wait for dew'), now: !!x.p, on: () => set({p: x.p ? '' : 'hold=150'})}] : [], ...['skill', 'burst'].includes(x?.w) ? [{text: T('Only if it is ready'), now: x.soft && !x.time, on: () => set({soft: !x.soft || !!x.time, time: ''})}, {text: T('Wait until it is ready, at most…'), now: !!x.time, on: () => askWait(x.time || '1', time => set({soft: true, time}))}, {text: T('Only while another cooldown lasts…'), now: !!x.gate && !isRounds(x.gate), on: () => askRest(keys, restOf(x.gate) || nextCast(tree(), path, j), gate => set({soft: true, time: '', gate}))}] : [], ...x ? [{text: T('Only in some rounds…'), now: isRounds(x.gate), on: () => askRounds(isRounds(x.gate) ? x.gate : 'odd', gate => set({gate}))}] : [], ...x?.gate ? [{text: T('Without the condition'), on: () => set({gate: ''})}] : [], null,
      ...j > 0 ? [{icon: 'back', text: T('Move earlier'), on: () => stepAct(path, j, j - 1)}] : [], ...j < n - 1 ? [{icon: 'next', text: T('Move later'), on: () => stepAct(path, j, j + 1)}] : [],
      {icon: 'bin', text: T('Remove'), bad: true, on: () => cutAct(path, j)}], {label: sign(a)[1]});
  };
  const newMenu = b => {
    // the windows that ask for a condition or a pause take the focus from the text, and close after the answer
    const field = textNow(), v = tree(), k = (field && whoAt(field)) || spot(v).node?.who || turnsIn(v).at(-1)?.who || keys[0], add = x => field ? setTimeout(() => typeKey(x, field)) : put(v => { drop(v, x); return x.then || x; });
    openMenu(b, [...keys.includes(k) ? offers(k).map(([text, x]) => ({icon: x.loop ? 'redo' : 'tune', text, on: () => add(x)})) : [], null, {icon: 'tune', text: T('Only in some rounds…'), on: () => askRounds('odd', t => add({when: roundsCondition(t), then: [], els: []}))}, {icon: 'pencil', text: T('Another condition'), on: () => askCondition(T('Another condition'), '', when => add({when, then: [], els: []}))}, {icon: 'plus', text: T('Pause'), on: () => askPause(30, wait => add({wait}))}], {label: T('Condition or pause')});
  };
  const turn = (e, path, list, i, here) => h('span', {class: 'turn' + (keys.includes(e.who) ? '' : ' odd') + (here === path ? ' here' : ''), style: tint(e.who, keys), 'data-turn': path,
    onclick: x => { x.stopPropagation(); if (x.target.closest('button')) return; spots[id] = path; show(); }},
    h('button', {type: 'button', id: `${id}-t${path}`, class: 'turn-who', 'aria-haspopup': 'true', onclick: x => turnMenu(x.currentTarget, path, e, list, i)}, face(e.who, 'round'), h('b', {}, character(e.who).name)),
    e.acts.map((a, j) => { const [t, n] = sign(a); return h('button', {type: 'button', id: `${id}-a${path}-${j}`, class: 'act', 'data-chip': `${path}|${j}`, title: n, 'aria-label': n, 'aria-haspopup': 'true', onclick: x => { lightKey(x.currentTarget); actMenu(x.currentTarget, path, j, a, e.acts.length); }, onkeydown: x => { if (x.key === 'Delete') { x.stopPropagation(); cutAct(path, j); } }}, t); }),
    !e.acts.length && h('span', {class: 'dim small'}, T('no actions yet')));
  const blocks = (list, at, here) => list.map((x, i) => {
    const path = at + i;
    if (x.who) return turn(x, path, list, i, here);
    if (!branchesOf(x).length) return h('span', {class: 'turn', 'data-turn': path}, h('button', {type: 'button', id: `${id}-t${path}`, class: 'act', 'aria-haspopup': 'true', title: x.wait != null ? T('Pause, frames') : null, onclick: b => openMenu(b.currentTarget, [...x.wait != null ? [{icon: 'pencil', text: T('Change the length'), on: () => askPause(x.wait, n => put(v => { placeOf(v, path).node.wait = n; }))}, {icon: 'tune', text: T('Only in some rounds…'), on: () => askRounds('odd', t => put(v => { const p = placeOf(v, path); p.list[p.i] = {when: roundsCondition(t), then: [p.node], els: []}; return p.node; }))}] : [], ...steps(path, list, i), remove(path, T('Remove'))], {label: T('Pause')})}, x.call || T('pause {0}', x.wait)));
    const branch = (b, name) => h('div', {class: 'branch' + (here === `${path}.${b}` ? ' here' : ''), 'data-branch': `${path}.${b}`, onclick: e => { e.stopPropagation(); if (e.target.closest('button')) return; spots[id] = `${path}.${b}`; show(); }}, h('button', {type: 'button', class: 'branch-name', id: `${id}-b${path}-${b}`, title: T('New turns go here'), onclick: () => { spots[id] = `${path}.${b}`; show(); $(`${id}-b${path}-${b}`)?.focus(); }}, name), x[b].length ? blocks(x[b], `${path}.${b}.`, here) : h('span', {class: 'dim small'}, T('nothing')));
    return h('div', {class: 'when', 'data-turn': path}, h('button', {type: 'button', class: 'when-head', id: `${id}-t${path}`, 'aria-haspopup': 'true', onclick: b => openMenu(b.currentTarget, [{icon: 'pencil', text: T('Change the condition'), on: () => askCondition(T('Change the condition'), x.loop || x.when, c => put(v => { placeOf(v, path).node[x.loop ? 'loop' : 'when'] = c; }))},
      ...x.when ? [{icon: 'swap', text: T('Swap the two branches'), on: () => put(v => { const n = placeOf(v, path).node; [n.then, n.els] = [n.els, n.then]; })}] : [], ...steps(path, list, i), {icon: 'close', text: T('Remove only the condition'), on: () => put(v => { const p = placeOf(v, path); p.list.splice(p.i, 1, ...p.node.body || p.node.then); return null; })}, remove(path, T('Remove with everything inside'))], {label: T('Condition')})},
      h('b', {}, T(x.loop ? 'While' : 'If')), condition(x.loop || x.when)), x.loop ? branch('body', T('repeat')) : [branch('then', T('then')), branch('els', T('otherwise'))]);
  });
  const dropped = ({path, j, make}, to, copy) => {
    if (!make && !copy && to.round === from) return put(v => j === null ? moveTurn(v, path, to) : moveAct(v, path, j, to));
    const goes = roundsNowIn(to.round), there = treeOf(ed.model.rounds[to.round]), mine = tree(), node = !make && placeOf(mine, path).node, aim = 'ed-round' + to.round;
    // a new action that lands beside no turn is pressed by the character that keys write to
    const last = () => (spots[aim] != null && placeOf(there, spots[aim])?.node?.who) || turnsIn(there).at(-1)?.who;
    const what = make ? make[0] === 'who' ? {node: {who: make[1], acts: []}} : {act: make[1] === 'attack' ? 'attack:1' : make[1], who: last(), fresh: true} : j === null ? {node: clone(node)} : {act: node.acts[j], who: node.who};
    const landed = putIn(there, what, to);
    if (!landed) return say(T('Add a character first.'));
    // parts that became equal by this stay apart, or the one it was dragged to would vanish
    for (const g of partsNow()) if (g.from) splits.add(g.from);
    atRound = to.round;
    change(m => {
      if (!make && !copy) { cutFrom(mine, path, j); store(m, codeOf(mine)); spots[id] = null; }
      spots[aim] = pathOf(there, landed) || null;
      for (let r = goes.from; r <= goes.to; r++) m.rounds[r] = codeOf(there);
    });
  };
  if (tree()) { box.dataset.round = from; draggable(box, dropped); }
  const show = () => {
    const v = tree();
    if (!v) return box.replaceChildren(empty(T('This round has variables or functions, so it is edited as gcsl.')));
    const saved = spots[id] != null && placeOf(v, spots[id]) ? spots[id] : String(v.length - 1);
    box.replaceChildren(...v.length ? blocks(v, '', saved) : [empty(T('No turns yet.'))]);
    queueMicrotask(relink);
  };
  const simple = tree();
  show();
  const press = e => {
    if (e.target.matches('textarea,select,input') || e.ctrlKey || e.metaKey || e.altKey || e.target.closest('.menu') || !tree()) return;
    const key = keyboard(keys).find(k => k[2] && k[2] === e.code), n = /^Digit([1-4])$/.exec(e.code)?.[1];
    if (key) addAct(e.shiftKey && key[0] === 'skill' ? 'skill[hold=1]' : e.shiftKey && key[0] === 'burst' ? 'burst?' : key[0]); else if (n && keys[n - 1]) addTurn(keys[n - 1]); else if (e.key === 'Backspace') back(); else return;
    e.preventDefault();
  };
  const name = roundsName(from, to), groups = partsNow(), i = groups.findIndex(g => g.from === from), like = groups[i + 1] || groups[i - 1];
  /** Rounds that stop being apart play what the part beside them does. */
  const join = () => { splits.delete(from); if (groups[i + 1]) splits.delete(groups[i + 1].from); atRound = like.from < from ? like.from : from; change(m => { store(m, m.rounds[like.from]); }); drawEditor(); $(`ed-round${atRound}-box`)?.focus({preventScroll: true}); };
  const split = () => { splits.add(from + 1); atRound = from; drawEditor(); $(`ed-round${from}-box`)?.focus({preventScroll: true}); };
  const card = asRounds(h('section', {class: 'card round round-part', id: id + '-box', tabindex: '0', 'aria-label': name, onkeydown: press, onfocusin: () => { atRound = from; showKeys(); }, onpointerdown: () => { atRound = from; showKeys(); }}, h('div', {class: 'row spread'}, h('h3', {}, name),
    h('div', {class: 'row'}, groups.length === 1 && act('plus', T('Separate first round'), split, 'quiet small'), like && act('close', T('Same as in: {0}', roundsName(like.from, like.to).toLowerCase()), join, 'quiet small'),
      code().trim() && simple && tool('bin', T('Clear the round'), () => { spots[id] = null; put(v => { v.splice(0); }); }, {id: id + '-clear', class: 'risky'}))), box), from, to, code);
  const bar = simple && h('div', {class: 'keys', role: 'group', 'data-from': from, 'aria-label': `${T('Add to the round')}: ${name}`}, h('div', {class: 'key-characters'}, keys.map((k, i) => h('button', {type: 'button', id: `${id}-k${i}`, 'data-new': 'who|' + k, title: T('A turn of {0}, key {1}', character(k).name, i + 1), 'aria-label': T('A turn of {0}, key {1}', character(k).name, i + 1), style: tint(k, keys), onclick: () => typeKey({who: k}) || addTurn(k)}, face(k, 'round'), icon('plus')))),
    keyboard(keys).map(([a, t], i) => h('button', {type: 'button', id: `${id}-p${i}`, class: 'key', 'data-new': 'act|' + a, title: sign(a)[1], 'aria-label': sign(a)[1], onclick: () => typeKey({act: a}) || addAct(a)}, t.length === 1 ? T(t) : t)),
    h('button', {type: 'button', id: id + '-if', class: 'key', 'aria-haspopup': 'true', onclick: e => newMenu(e.currentTarget)}, T('Condition or pause')), tool('undo', T('Remove the last action'), () => typeKey({back: true}) || back(), {id: id + '-back'}), groups.length > 1 && h('span', {class: 'dim small'}, name));
  if (bar) draggable(bar, dropped);
  return {card, bar};
}

const splits = new Set(); // rounds that begin a part of their own though they are equal to the one before
let atRound = 0; // the first round of the part the keys write to
const roundsName = (from, to) => from === to ? T('Round {0}', from + 1) : T('Rounds {0}–{1}', from + 1, to + 1);
const partsNow = () => partsOfRounds(ed.model.rounds, splits);
const roundsNowIn = round => partsNow().find(g => g.from === round);
/** Are there parts that differ in nothing yet? */
const setApart = () => partsNow().length > partsOfRounds(ed.model.rounds).length;
/** Only the keys of the part that is being written are seen. */
function showKeys() {
  for (const x of document.querySelectorAll('.whole .keys')) x.hidden = +x.dataset.from !== atRound;
  for (const x of document.querySelectorAll('.whole .round-part')) x.classList.toggle('now', x.id === `ed-round${atRound}-box`);
}
/** Take the rotation from the clipboard in place of the one on the screen, in the short notation or in gcsl. */
async function pasteRotation() {
  const e = ed, keys = e.model.characters.map(x => x.key);
  const take = async text => {
    const r = plainGcsl(text, keys) ? {rounds: spread(text, oneLine), notes: []} : looksStellar(text, keys) ? readRounds(text, keys) : null;
    if (!r) throw new Error(T('There is no rotation of this team in it.'));
    if (ed !== e) return;
    splits.clear();
    atRound = 0;
    const step = change(m => bring(m, () => { m.rounds = r.rounds; }));
    say(`${T('The rotation is replaced.')} ${r.notes.join('. ')}`.trim(), step && T('Undo'), step && (() => takeBack(e, step)));
  };
  let text;
  // the browser may ask first, and the answer may be no
  try { text = await navigator.clipboard.readText(); } catch { return pasteDialog(take); }
  await take(text);
}
function pasteDialog(take) {
  const area = h('textarea', {rows: 9, spellcheck: 'false', 'aria-label': T('Rotation')});
  dialog(dialogHead(T('Paste a rotation')), h('p', {class: 'dim'}, T('The browser does not let the page read the clipboard. Paste the text here.')), area, h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: guard(async () => { await take(area.value); shut(); })}, T('Replace the rotation'))));
  area.focus();
}
const oneLine = s => s.replace(/\s+/g, ' ').trim();
/** Is it gcsl with whole names of actions, and only of this team? */
function plainGcsl(text, keys) {
  const v = textsIn(text).flatMap(x => turnsIn(treeOf(oneLine(x)) || [{who: '', acts: []}]));
  return v.some(x => x.acts.length) && v.every(x => keys.includes(x.who) && x.acts.every(a => /^[a-z_]{4,}$/.test(partsOf(a)?.w)));
}

/** The whole rotation: the blocks of its parts and, for every look as text, the fields of the parts one right under another. What the rounds are called stands
    beside a field and is not a part of its text. An empty line in the only field sets the first round
    apart, and Backspace at the start of a field puts it back to the one above. More parts than two are shown if they are there, but cannot be made here. */
function rotationField() {
  const keys = ed.model.characters.map(x => x.key), id = 'ed-whole', own = [ed.id, idNow(ed.model), id].join(), parts = h('div', {class: 'round-parts'}), bars = h('div', {class: 'part-keys', onmousedown: e => { if (textNow()) e.preventDefault(); }}), rounds = () => ed.model.rounds, stamp = () => rounds().join('\n');
  const simple = rounds().every(treeOf), on = k => looks.includes(k) || k === 'gcsl' && !simple, groups = partsNow(), starts = groups.map(g => g.from), fields = {};
  const notes = h('ul', {class: 'warn small notes', role: 'status', hidden: true});
  const draw = () => {
    if (!on('blocks')) return;
    const made = groups.map(g => roundField(g.from, g.to));
    atRound = groups.findLast(g => g.from <= atRound).from;
    parts.replaceChildren(...made.map(x => x.card));
    bars.replaceChildren(...made.map(x => x.bar).filter(Boolean));
    queueMicrotask(showKeys);
  };
  const tell = list => { notes.hidden = !list.length; notes.replaceChildren(...list.map(s => h('li', {}, s))); };
  const texts = k => fields[k].map(f => f.area.value), showShort = () => { short.hidden = texts('stellar').every(s => shorten(s, keys) === s); };
  const short = h('button', {type: 'button', id: id + '-short', class: 'quiet small', hidden: true, title: T('CA D CA D becomes 2[CA D]'), onclick: () => {
    // as if it was typed, so that Ctrl+Z in the field brings the long text back
    const type = (e, s) => { e.focus(); e.select(); if (!document.execCommand('insertText', false, s)) { e.value = s; e.dispatchEvent(new Event('input')); } };
    const done = fields.stellar.map(f => [f.area, f.area.value, shorten(f.area.value, keys)]).filter(([, long, s]) => s !== long);
    for (const [e, , s] of done) type(e, s);
    // the rotation is the same, so the undo of the team knows nothing about it
    say(T('The repeats are folded.'), T('Undo'), () => { for (const [e, long, s] of done) if (e.isConnected && e.value === s) type(e, long); });
  }}, T('Fold the repeats'));
  /** Put a text into a field and color it. */
  const fill = (f, s) => { f.area.value = f.first = s; f.paint(); };
  // what could not be read stays in the text, or a typo in a name would take the whole turn away
  const stellar = () => {
    const w = written[own], kept = w?.stamp === stamp() && w.starts + '' === starts + '', made = kept ? w.texts : starts.map(r => toStellar(rounds()[r], keys));
    fields.stellar.forEach((f, i) => { fill(f, made[i] ?? ''); f.area.readOnly = made[i] === null; });
    showShort();
    tell(kept ? w.notes : made.includes(null) ? [T('This round has something that the short notation has no words for, so it is written only in gcsl.')] : []);
  };
  const gcsl = () => fields.gcsl.forEach((f, i) => fill(f, rounds()[starts[i]]));
  const read = (k, list) => { if (k === 'gcsl') return {codes: list.map(oneLine), notes: []}; const v = list.map(s => fromStellar(s, keys)); return {codes: v.map(x => x.code), notes: [...new Set(v.flatMap(x => x.notes))]}; };
  /** Write the texts of the parts that begin at `at` into the rotation. */
  const store = (k, list, at, tag, redraw) => {
    const r = read(k, list), all = fillRounds(at, r.codes);
    splits.clear();
    for (const x of at) if (x) splits.add(x);
    if (k === 'stellar') written[own] = {stamp: all.join('\n'), starts: at, texts: list, notes: r.notes};
    return [change(m => { m.rounds = all; }, tag, redraw), r.notes];
  };
  /** Other parts than before: everything is drawn anew, and the caret goes to its place in part `i`. */
  const recut = (k, list, at, i, caret) => {
    atRound = at[i];
    if (!store(k, list, at, null, true)[0]) drawEditor();
    const e = $(`${id}-${k}-${i}`);
    e?.focus();
    e?.setSelectionRange(caret, caret);
  };
  const joined = (k, a, b) => a.trim() === b.trim() || !b.trim() ? a : !a.trim() ? b : a + (k === 'gcsl' && !/[;}]\s*$/.test(a) ? ';' : '') + '\n' + b;
  const typed = (k, i) => {
    const typing = () => {
      const area = f.area, blocks = blocksOf(area.value), cut = groups.length === 1 && blocks.length === 2, list = texts(k);
      if (cut) { const head = blocksOf(area.value.slice(0, area.selectionStart)); return recut(k, blocks, [0, 1], head.length - 1, head.at(-1).length); }
      const [, told] = store(k, list, starts, `${id}-${k}-${i}`, false);
      if (k === 'stellar') { tell([...blocks.length > 1 ? [onlyFirst()] : [], ...told]); showShort(); }
      if (k !== 'gcsl' && fields.gcsl) gcsl();
      if (k !== 'stellar' && fields.stellar) stellar();
      draw();
    };
    const join = (e, j) => { // part `j` goes to the end of the one above it
      e.preventDefault();
      const list = texts(k).map(s => blocksOf(s).join('\n')), whole = joined(k, list[j - 1], list[j]);
      if (!e.repeat) recut(k, list.toSpliced(j - 1, 2, whole), starts.toSpliced(j, 1), j - 1, whole.startsWith(list[j - 1]) ? list[j - 1].length : 0);
    };
    const leave = (e, j, end) => { const to = fields[k][j]?.area; if (!to) return; e.preventDefault(); to.focus(); const at = end ? to.value.length : 0; to.setSelectionRange(at, at); };
    const press = e => {
      const {value: s, selectionStart: a, selectionEnd: b, readOnly} = f.area, start = a === b && !a, end = a === b && a === s.length;
      if ((e.ctrlKey || e.metaKey) && !e.altKey) {
        // a field that was just drawn has nothing of its own to undo
        const back = e.code === 'KeyZ' && !e.shiftKey && s === f.first ? undo : (e.code === 'KeyY' || e.code === 'KeyZ' && e.shiftKey) && s === f.first ? redo : null;
        if (back) { e.preventDefault(); back(); if (document.activeElement === document.body) $(`${id}-${k}-0`)?.focus(); }
        return;
      }
      if (e.shiftKey || e.altKey || e.isComposing) return;
      if (e.key === 'Backspace' && start && i && !readOnly && !fields[k][i - 1].area.readOnly) join(e, i);
      else if (e.key === 'Delete' && end && fields[k][i + 1] && !readOnly && !fields[k][i + 1].area.readOnly) join(e, i + 1);
      else if (/^Arrow(Up|Left)$/.test(e.key) && start) leave(e, i - 1, true);
      else if (/^Arrow(Down|Right)$/.test(e.key) && end) leave(e, i + 1, false);
    };
    const {from, to} = groups[i], name = `${T('Rotation text')}, ${k === 'gcsl' ? 'gcsl' : T('the short notation')}` + (groups.length > 1 ? `, ${roundsName(from, to)}` : '');
    const f = inkField({id: `${id}-${k}-${i}`, rows: 1, spellcheck: 'false', autocapitalize: 'off', autocomplete: 'off', 'aria-label': name, onfocus: () => { atRound = from; showKeys(); }, onkeydown: press, oninput: typing}, s => inked(k === 'gcsl' ? inkOfGcsl(s) : inkOf(s, keys), keys));
    return f;
  };
  const look = (k, name, ...tools) => {
    fields[k] = groups.map((g, i) => typed(k, i));
    return h('div', {class: 'look'}, lookHead(name, ...tools), h('div', {class: 'glued'}, fields[k].map((f, i) => h('div', {class: 'glued-part'}, groups.length > 1 && h('span', {class: 'glued-round', 'aria-hidden': 'true', title: roundsName(groups[i].from, groups[i].to), onclick: () => f.area.focus()}, groups[i].from === groups[i].to ? groups[i].from + 1 : `${groups[i].from + 1}–${groups[i].to + 1}`), f.box))));
  };
  const paste = tool('paste', T('Replace the whole rotation with the copied one'), guard(pasteRotation), {id: id + '-paste'});
  const shown = [on('stellar') && look('stellar', T('Short notation'), short, tool('copy', T('Copy the rotation in the short notation'), () => copyRotation(rounds(), keys), {id: id + '-copy'}), paste, h('button', {type: 'button', id: id + '-for-stellar', class: 'quiet small', title: T('Copies the rotation the way Stellar Optimizer understands it'), onclick: () => copyForStellar(rounds(), keys)}, T('Copy for Stellar'))), on('gcsl') && look('gcsl', 'gcsl', !on('stellar') && paste)].filter(Boolean);
  if (fields.gcsl) gcsl();
  if (fields.stellar) stellar();
  draw();
  return h('section', {class: 'card whole', 'aria-label': T('Rotation')}, on('blocks') && [parts, bars], shown.length > 0 && h('div', {class: 'looks'}, shown), fields.stellar && notes);
}

/** A round, or several equal ones, as it is read: a press on a key only shows it on the timeline. In the looks chosen for the editor. */
function readRound(model, {from, to}, href) {
  const code = model.rounds[from], keys = model.characters.map(x => x.key), tree = treeOf(code), title = from === to ? T('Round {0}', from + 1) : T('Rounds {0}–{1}', from + 1, to + 1);
  const blocks = (list, at = '') => list.map((x, i) => {
    const path = at + i;
    if (x.who) return h('span', {class: 'turn', style: tint(x.who, keys)}, h(href ? 'a' : 'span', {class: 'turn-who', href: href?.(x.who)}, face(x.who, 'round'), h('b', {}, character(x.who).name)), x.acts.map((a, j) => { const [t, n] = sign(a); return h('button', {type: 'button', class: 'act', 'data-chip': `${path}|${j}`, title: n, 'aria-label': n, 'aria-pressed': 'false', onclick: e => lightKey(e.currentTarget, true)}, t); }));
    if (!branchesOf(x).length) return h('span', {class: 'turn'}, h('span', {class: 'act'}, x.call || T('pause {0}', x.wait)));
    const branch = (b, name) => h('div', {class: 'branch'}, h('span', {class: 'branch-name'}, name), x[b].length ? blocks(x[b], `${path}.${b}.`) : h('span', {class: 'dim small'}, T('nothing')));
    return h('div', {class: 'when'}, h('span', {class: 'when-head'}, h('b', {}, T(x.loop ? 'While' : 'If')), condition(x.loop || x.when, model.characters)), x.loop ? branch('body', T('repeat')) : [branch('then', T('then')), branch('els', T('otherwise'))]);
  });
  const stellar = looks.includes('stellar') && toStellar(code, keys), text = (name, s, list) => h('div', {class: 'look'}, lookHead(name, list !== null && name !== 'gcsl' && copyTool(`read-copy${from}`, () => s)), h('code', {}, inked(list, keys)));
  const gcsl = looks.includes('gcsl') || !tree && (looks.includes('blocks') || stellar === null);
  return oneStop(asRounds(h('section', {class: 'card round'}, h('h3', {}, title), tree && looks.includes('blocks') && h('div', {class: 'turns'}, blocks(tree)),
    (stellar || gcsl) && h('div', {class: 'looks'}, stellar && text(T('Short notation'), stellar, inkOf(stellar, keys)), gcsl && text('gcsl', code, inkOfGcsl(code)))), from, to, () => code));
}

// ---------------------------------------------------------------------------------------------
// Several rotations of the team. A rotation is edited like a document, after the multi-targets of the user's fork of Genshin
// Optimizer: changes are kept at once, but the saved version stays until Save, and "Save as new" leaves it as it was.

const sides = new Map(); // damage of rotations that were played: the mean, or nothing if it cannot be played
const sideOf = i => { const r = ed.model.rotations[i]; return r.rounds ? {...ed.model, rounds: r.rounds} : ed.model; };
const sideKey = (m, lag) => flat(played(m)) + lag;
/** Everything that belongs to the rotation on the screen starts anew with another one. */
function turnTo(f) {
  for (const k in spots) delete spots[k];
  splits.clear();
  ed.writing = false;
  manage(f);
}
/** Are the rotations shown by name? The only one has a name if it was given one or is left of several. */
const tabbed = m => several(m) || !!rotationNow(m).name;
const renameRotation = (r = rotationNow(ed.model)) => { const e = ed; askName(T('Rotation name'), r.name, 60, name => { if (ed === e) manage(m => { const x = m.rotations.find(x => x.id === r.id); if (x) x.name = name; }); }); };
function saveRotation() {
  if (unsaved(ed.model)) manage(m => { rotationNow(m).saved = [...m.rounds]; });
}
/** The changes go to the new rotation, and this one is again as it was saved. */
function saveAsNew() {
  const e = ed;
  turnTo(m => { const r = rotationNow(m), rounds = m.rounds; m.rounds = [...r.saved]; addRotation(m, [...rounds], r.name && nextName(m, r.name)); });
  const r = rotationNow(e.model);
  say(T('Saved as “{0}”', r.name), T('Rename'), () => { if (ed === e) renameRotation(r); });
}
const discardChanges = () => { for (const k in spots) delete spots[k]; change(m => { m.rounds = [...rotationNow(m).saved]; }); };
/** Whether the rotation on the screen is saved, and what can be done about it. */
function savesBar() {
  const m = ed.model, dirty = unsaved(m), then = (f, id) => () => { f(); $(id)?.focus(); };
  if (!dirty && unwritten(m.rounds)) return h('span', {id: 'ed-saves', hidden: true});
  return h('div', {id: 'ed-saves', class: 'row saves', role: 'group', 'aria-label': T('Saving the rotation')}, h('span', {class: 'small save-state'}, h('span', {class: 'draft' + (dirty ? '' : ' off')}, T('Unsaved changes')), h('span', {class: 'dim' + (dirty ? ' off' : '')}, T('Saved'))),
    h('button', {id: 'ed-save', type: 'button', disabled: !dirty, title: 'Ctrl+S', onclick: then(saveRotation, 'ed-save-new')}, T('Save')),
    m.rotations.length < MOST_ROTATIONS && h('button', {id: 'ed-save-new', type: 'button', title: T('Makes a new rotation of what is on the screen. This one stays as it was saved.'), onclick: then(saveAsNew, 'ed-save-new')}, T('Save as new')),
    h('button', {id: 'ed-discard', type: 'button', disabled: !dirty, title: T('Back to the saved version. You can undo this.'), onclick: then(discardChanges, 'ed-save-new')}, T('Discard')));
}
/** While somebody is typing, only this is drawn anew. */
function drawSaves() {
  $('ed-saves')?.replaceWith(savesBar());
  ed.model.rotations.forEach((r, i) => { const x = $('ed-draft' + i); if (x) x.hidden = !unsaved(ed.model, r); });
}
/** The rotations to choose from and the saving of the chosen one; for a team with one, no tabs. */
function rotationPicker() {
  const e = ed, m = e.model, list = m.rotations, now = chosenOf(m);
  const blank = () => turnTo(m => addRotation(m, Array(6).fill('')));
  // a deleted one can be put back until the team is left; its steps of Undo are still there
  const putBack = (r, at) => {
    if (!e.removed.includes(r)) return;
    if (e.model.rotations.length >= MOST_ROTATIONS) return say(T('A team has at most {0} rotations.', MOST_ROTATIONS));
    e.removed = e.removed.filter(x => x !== r);
    // an imported team may have taken its id
    if (e.model.rotations.some(x => x.id === r.id)) r.id = newId();
    if (e.model.rotations.some(x => x.name === r.name)) r.name = nextName(e.model, r.name);
    turnTo(m => { const i = Math.min(at, m.rotations.length); m.rotations.splice(i, 0, r); chooseRotation(m, i); });
  };
  const add = b => {
    const others = (stacks().find(s => s.id === teamId(m.characters.map(x => x.key)))?.v || []).filter(x => x.id !== e.id && x.model.rounds.length);
    openMenu(b.currentTarget, [...!unwritten(m.rounds) ? [{icon: 'copy', text: T('A copy of this one'), on: () => turnTo(m => addRotation(m, [...m.rounds]))}] : [], {icon: 'plus', text: T('An empty one'), on: blank},
      ...others.length ? [null, T('From your other variants'), ...others.map(x => ({text: x.name, note: x.rating ? int(x.rating.mean) : '', on: () => turnTo(m => addRotation(m, unpack(x.model).rounds))}))] : [],
      ...e.removed.length ? [null, T('Put back a deleted one'), ...e.removed.map(r => ({icon: 'undo', text: r.name, on: () => putBack(r, m.rotations.length)}))] : []], {label: T('Add a rotation')});
  };
  const more = b => openMenu(b.currentTarget, [{icon: 'pencil', text: T('Rename'), on: () => renameRotation()},
    ...several(m) ? [{icon: 'bin', text: T('Delete'), bad: true, on: () => {
      const r = {...list[now], rounds: [...e.model.rounds]};
      turnTo(m => removeRotation(m, now));
      e.removed.push(r);
      say(T('Deleted: {0}', r.name), T('Undo'), () => { if (ed === e) putBack(r, now); });
    }}] : []], {label: T('Actions')});
  const plus = list.length < MOST_ROTATIONS && h('button', {id: 'ed-rot-add', type: 'button', class: 'quiet', 'aria-haspopup': 'true', onclick: add}, icon('plus'), T('Add a rotation'));
  return h('div', {class: 'row rotations'}, tabbed(m) && h('div', {class: 'row', role: 'group', 'aria-label': T('Rotations of the team')}, list.map((r, i) => h('span', {class: 'rotation-tab'}, h('button', {id: 'ed-rot' + i, type: 'button', class: 'press', title: r.name, 'aria-pressed': String(i === now), onclick: () => { if (i !== now) turnTo(m => chooseRotation(m, i)); }}, h('span', {class: 'cut'}, r.name), h('span', {id: 'ed-draft' + i, class: 'draft', title: T('Unsaved changes'), hidden: !unsaved(m, r)}, h('span', {class: 'unseen'}, T('Unsaved changes'))), h('b', {id: 'ed-side' + i, class: 'num dim'})),
    i === now && tool('dots', T('Rename or delete “{0}”', r.name), more, {id: 'ed-rot-more', 'aria-haspopup': 'true'})))), plus, savesBar());
}
/** The damage of every rotation beside its name. Those that are not chosen are played after the chosen one. */
function drawRotations() {
  const e = ed, turn = e.turn, list = e.model.rotations;
  if (!list || !$('ed-side0')) return;
  if (fresh(e)) sides.set(sideKey(e.model, e.lag), 2 * e.result.whole >= e.result.each.length ? e.result.mean : null);
  const need = [];
  list.forEach((_, i) => {
    const m = sideOf(i), no = trouble(m), key = !no && sideKey(m, e.lag), mean = sides.get(key), box = $('ed-side' + i);
    box.textContent = no || e.error && m === e.model ? '—' : mean === undefined ? '…' : mean === null ? T('unplayable') : int(mean);
    box.title = no ? no.text : '';
    if (key && mean === undefined && m !== e.model) need.push({m: played(m), key});
  });
  // the chosen one goes first, unless it cannot be played
  if (!need.length || !(fresh(e) || trouble(e.model) || e.error) || e.sideTurn === turn) return;
  e.sideTurn = turn;
  const going = () => ed === e && e.turn === turn && !!$('ed-side0');
  playMany(need.map(x => x.m), e.lag, going, () => {}).then(got => {
    need.forEach((x, i) => { if (got[i] !== undefined) sides.set(x.key, got[i] && got[i].mean); });
    if (e.sideTurn === turn) e.sideTurn = null;
    if (going() && need.every((_, i) => got[i] !== undefined)) drawRotations();
  }).catch(err => say(err.message));
}

// ---------------------------------------------------------------------------------------------
// The ways to begin

/** The best rotations of the Base that fit: this team's own, then those of teams with one other character. */
async function ready4(keys) {
  const id = teamId(keys), mineKeys = keys.map(teamKey), near = keys.length < 4 ? [] : baseTeams.filter(s => s.id !== id && s.characters.length === 4 && s.characters.filter(k => mineKeys.includes(k)).length === 3).slice(0, 4), out = [];
  for (const s of [baseTeams.find(s => s.id === id), ...near].filter(Boolean)) {
    const d = await baseTeam(s.id), dry = ed?.model.dry ? 'none' : 'usual', best = r => d.calcs.filter(c => c.rotation === r.id && plays(c)).sort((a, b) => (b.energy === dry) - (a.energy === dry) || b.mean - a.mean)[0];
    const list = d.rotations.map(r => ({r, c: best(r)})).filter(x => x.c).sort((a, b) => b.c.mean - a.c.mean).slice(0, s.id === id ? 4 : 1);
    for (const {r, c} of list) {
      const other = c.characters.map(x => x.key).find(k => !mineKeys.includes(teamKey(k))), here = keys.find(k => !s.characters.includes(teamKey(k)));
      out.push({characters: c.characters.map(x => x.key), builds: s.id === id ? c.characters : null, mean: c.mean, other, here, use: m => { m.rounds = unpack({characters: c.characters, rounds: r.rounds, dry: false}).rounds; if (other && here) handOver(m, other, here); }});
    }
  }
  return out;
}
/** Whose builds come with a ready rotation of the same team: `take` are those who still have what they joined with, `stay` those
    whose own build differs. Several rotations share the builds, so there nobody's changes. */
function comingBuilds(m, builds, start) {
  const bare = ({linked, picked, off, ...x}) => x, same = (x, y) => y && sameBuild(bare(x), bare(y)), of = x => builds.find(y => y.key === x.key), other = m.characters.filter(x => !same(x, of(x)));
  const take = other.filter(x => !several(m) && !x.linked && of(x) && same(x, start.get(x.key))).map(x => x.key);
  return {take, stay: other.map(x => x.key).filter(k => !take.includes(k))};
}
/** Take a ready rotation, with the builds that come with it. */
function useReady(x, {take}) {
  const e = ed, step = change(m => { bring(m, x.use); m.characters = m.characters.map(y => take.includes(y.key) ? {...clone(x.builds.find(z => z.key === y.key)), ...y.off && {off: y.off}, ...'linked' in y && {linked: y.linked}} : y); });
  if (take.length) say(T('Builds came with the rotation: {0}', teamNames(take)), T('Undo'), () => takeBack(e, step));
}
/** Take only the rotation from a config of the same team: its other rotations and the gear stay. */
function importRotation() {
  const e = ed, names = m => m.characters.map(x => x.key).sort().join();
  takeDialog(T('Import a rotation'), T('The short notation for this team, or a whole gcsim config. It goes into the chosen rotation. The gear and the other rotations stay.'), v => {
    if (ed !== e) return;
    if (names(v.model) !== names(e.model)) throw new Error(T('This is a rotation of another team: {0}.', teamNames(v.model.characters.map(x => x.key))));
    change(m => bring(m, m => { m.rounds = unpack(v.model).rounds; }));
    if (v.notes?.length) say(v.notes.join('. '));
  }, e.model);
}
/** Instead of empty rounds: find, write, take a ready one or paste. */
function beginRotation() {
  const e = ed, keys = e.model.characters.map(x => x.key), box = h('div', {class: 'ready'}), way = (cls, art, title, text, on) => h('button', {type: 'button', class: 'way ' + cls, onclick: on}, h('span', {class: 'way-art', 'aria-hidden': 'true'}, art), h('span', {class: 'way-text'}, h('b', {}, title), h('span', {class: 'dim small'}, text)), icon('next'));
  const line = (k, w) => h('span', {class: 'ghost'}, keys.map((_, i) => face(keys[(i + k) % keys.length], 'round')), h('i', {style: `width:${w}px`})), few = keys.slice(0, 2);
  Promise.all([ready4(keys), Promise.all(keys.map(async k => [k, await gearFor(k)]))]).then(([list, start]) => {
    if (ed !== e || !list.length) return;
    start = new Map(start);
    const about = (x, {stay}) => x.other ? T('The number is with {1}; {0} takes those turns', character(x.here).name, character(x.other).name) : !x.builds ? T('Only the rotation is taken') : stay.length === keys.length ? T('The number is with the builds of the Base; all of yours stay') : stay.length ? T('The number is with the builds of the Base; yours stay: {0}', teamNames(stay)) : T('With these builds');
    box.replaceChildren(h('h3', {}, T('Ready rotations from the Base')), h('div', {class: 'ready-list'}, list.map(x => { const come = x.builds ? comingBuilds(e.model, x.builds, start) : {take: [], stay: []}; return h('button', {type: 'button', class: 'team-line', onclick: () => useReady(x, come)}, h('span', {class: 'faces'}, x.characters.map(k => face(k, 'round' + (k === x.other ? ' away' : '')))), h('span', {class: 'way-text'}, h('b', {class: 'num'}, int(x.mean), h('span', {class: 'dim small'}, ' DPS')), h('span', {class: 'dim small'}, about(x, come))), icon('next')); })));
  }).catch(err => say(err.message));
  return h('section', {class: 'card begin'}, h('div', {class: 'begin-in'},
    way('first', [line(0, 84), line(1, 64), line(2, 48)], T('Find a rotation'), T('The search plays thousands of rotations in this browser and keeps the best.'), searchEdited),
    h('div', {class: 'ways'}, way('tall-way', h('span', {class: 'turns'}, few.map((k, i) => h('span', {class: 'turn', style: tint(k, keys)}, face(k, 'round'), (i ? ['N2', 'C'] : ['E', 'Q']).map(t => h('span', {class: 'act'}, t))))), T('Write it myself'), T('Characters and keys, press by press.'), () => { e.writing = true; drawEditor(); $('ed-round0-box')?.focus(); }),
      way('tall-way', h('span', {class: 'turns'}, keys.map(k => h('span', {class: 'turn', style: tint(k, keys)}, face(k, 'round'), h('span', {class: 'act'}, 'E'), h('span', {class: 'act'}, 'Q' + '?')))), T('Everyone uses skill and burst'), T('A simple start to change later.'), () => change(m => bring(m, m => { m.rounds = m.rounds.map(() => write(keys.map(k => ({who: k, acts: ['skill', 'burst?']})))); })))),
    way('', icon('download'), T('Paste a rotation'), T('In the short notation for this team, or a whole gcsim config.'), several(ed.model) ? importRotation : importHere), box));
}
