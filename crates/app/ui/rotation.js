'use strict';
// Writing a rotation: turns with portraits and keys, the ways to begin, laid out after Stellar Optimizer
// (docs/interface.md). The text of a round stays the only thing that is stored. Loaded before edit.js, whose model it changes.

const KEYBOARD = [['skill', 'E', 'KeyE'], ['skill[hold=1]', 'E↓', ''], ['burst', 'Q', 'KeyQ'], ['burst?', 'Q?', ''], ['attack', 'N', 'KeyN'], ['charge', 'C', 'KeyC'], ['dash', 'D', 'KeyD'], ['jump', 'J', 'KeyJ'], ['walk', 'W', 'KeyW']];
// Only for those who can: the plunge of Kazuha after his skill
const ONLY = {kaedeharakazuha: [['high_plunge', 'P', 'KeyP']]};
const keyboard = who => [...KEYBOARD, ...who.flatMap(k => ONLY[k] || [])];
let asText = localStorage.getItem('rotation') === 'text';
const spots = {}; // the turn that new actions go to, by field; the last one if there is none

/** An action in parts: `burst?`, `attack:3`, `skill[hold=1]`. */
const partsOf = a => { const [, w, p, soft, n] = a.match(/^(\w+)(?:\[(.*?)\])?(\?)?(?::(\d+))?$/) || []; return w && {w, p, soft: !!soft, n: +n || 1}; };
const joinParts = x => x.w + (x.p ? `[${x.p}]` : '') + (x.soft ? '?' : '') + (x.n > 1 || x.w === 'attack' ? ':' + x.n : '');
const moved = (v, i, to) => { v.splice(to, 0, ...v.splice(i, 1)); };

/** One round, or several equal ones from `from` to `to`. */
function roundField(from, to) {
  const keys = ed.model.characters.map(x => x.key), id = 'ed-round' + from, box = h('div', {class: 'turns'}), mark = h('span', {class: 'dim small'}), code = () => ed.model.rounds[from], simple = plain(code());
  const put = f => change(m => { const v = turns(m.rounds[from]); f(v); const s = write(v); for (let i = from; i <= to; i++) m.rounds[i] = s; });
  const spot = v => { const i = spots[id]; return i != null && v[i]?.who ? i : v.findLastIndex(e => e.who); };
  const addTurn = k => put(v => { const i = v.length ? spot(v) + 1 || v.length : 0; v.splice(i, 0, {who: k, acts: []}); spots[id] = i; });
  const addAct = a => {
    const v = turns(code()), i = spot(v);
    if (i < 0) return say(T('Add a character first.'));
    put(v => {
      const e = v[i], last = e.acts.length && partsOf(e.acts.at(-1));
      if (a === 'attack' && last?.w === 'attack') e.acts[e.acts.length - 1] = joinParts({...last, n: last.n + 1}); else e.acts.push(a === 'attack' ? 'attack:1' : a);
    });
  };
  const back = () => put(v => {
    const i = spot(v), e = v[i];
    if (!e) return;
    const last = e.acts.length && partsOf(e.acts.at(-1));
    if (last?.w === 'attack' && last.n > 1) e.acts[e.acts.length - 1] = joinParts({...last, n: last.n - 1}); else if (e.acts.length) e.acts.pop(); else { v.splice(i, 1); spots[id] = i ? i - 1 : null; }
  });
  const turnMenu = (b, i, e, n) => openMenu(b, [...keys.filter(k => k !== e.who).map(k => ({face: face(k, 'round'), text: T('Give to {0}', character(k).name), on: () => put(v => { v[i].who = k; })})), null,
    ...i > 0 ? [{icon: 'back', text: T('Move earlier'), on: () => put(v => { moved(v, i, i - 1); spots[id] = i - 1; })}] : [], ...i < n - 1 ? [{icon: 'next', text: T('Move later'), on: () => put(v => { moved(v, i, i + 1); spots[id] = i + 1; })}] : [],
    {icon: 'copy', text: T('Duplicate'), on: () => put(v => { v.splice(i + 1, 0, {...v[i], acts: [...v[i].acts]}); })}, {icon: 'bin', text: T('Remove the turn'), bad: true, on: () => { spots[id] = null; put(v => v.splice(i, 1)); }}], {label: character(e.who).name});
  const actMenu = (b, i, j, a, n) => {
    const x = partsOf(a), set = y => put(v => { v[i].acts[j] = joinParts({...x, ...y}); });
    openMenu(b, [...x?.w === 'attack' ? Array.from({length: Math.max(6, x.n)}, (_, k) => ({text: T('N') + (k + 1), now: x.n === k + 1, on: () => set({n: k + 1})})) : [],
      ...x?.w === 'skill' && (!x.p || x.p === 'hold=1') ? [{text: T('Hold the skill'), now: !!x.p, on: () => set({p: x.p ? '' : 'hold=1'})}] : [], ...['skill', 'burst'].includes(x?.w) ? [{text: T('Only if it is ready'), now: x.soft, on: () => set({soft: !x.soft})}] : [], null,
      ...j > 0 ? [{icon: 'back', text: T('Move earlier'), on: () => put(v => moved(v[i].acts, j, j - 1))}] : [], ...j < n - 1 ? [{icon: 'next', text: T('Move later'), on: () => put(v => moved(v[i].acts, j, j + 1))}] : [],
      {icon: 'bin', text: T('Remove'), bad: true, on: () => put(v => v[i].acts.splice(j, 1))}], {label: e2(a)});
  };
  const e2 = a => sign(a)[1];
  let drag = null;
  const show = () => {
    const c = code(), v = turns(c), now = spot(v), twin = from > 0 && from === to && c.trim() ? ed.model.rounds.findIndex((x, i) => i < from && x.trim() === c.trim()) : -1;
    mark.textContent = twin >= 0 ? T('same as round {0}', twin + 1) : '';
    if (!plain(c)) return box.replaceChildren(empty(T('This round has conditions, so it is edited as text.')));
    box.replaceChildren(...v.length ? v.map((e, i) => !e.who ? h('span', {class: 'turn'}, e.acts.map(a => h('span', {class: 'act'}, a)), tool('close', T('Remove'), () => put(v => v.splice(i, 1)))) : h('span', {class: 'turn' + (keys.includes(e.who) ? '' : ' odd') + (i === now ? ' here' : ''), style: tint(e.who, keys), draggable: 'true',
      onclick: x => { if (x.target.closest('button')) return; spots[id] = i; show(); },
      ondragstart: x => { drag = i; x.dataTransfer.effectAllowed = 'move'; x.dataTransfer.setData('text/plain', ''); }, ondragover: x => { if (drag !== null) x.preventDefault(); }, ondrop: x => { x.preventDefault(); if (drag === null || drag === i) return; const a = drag; drag = null; spots[id] = i; put(v => moved(v, a, i)); }, ondragend: () => { drag = null; }},
      h('button', {type: 'button', id: `${id}-t${i}`, class: 'turn-who', 'aria-haspopup': 'true', onclick: x => turnMenu(x.currentTarget, i, e, v.length)}, face(e.who, 'round'), h('b', {}, character(e.who).name)),
      e.acts.map((a, j) => { const [t, n] = sign(a); return h('button', {type: 'button', id: `${id}-a${i}-${j}`, class: 'act', title: n, 'aria-label': n, 'aria-haspopup': 'true', onclick: x => actMenu(x.currentTarget, i, j, a, e.acts.length), onkeydown: x => { if (x.key === 'Delete') { x.stopPropagation(); put(v => v[i].acts.splice(j, 1)); } }}, t); }),
      !e.acts.length && h('span', {class: 'dim small'}, T('no actions yet')))) : [empty(T('No turns yet.'))]);
  };
  const area = (asText || !simple) && h('textarea', {id, rows: 3, spellcheck: 'false', autocapitalize: 'off', 'aria-label': T('Rotation text'), value: code(), oninput: () => { change(m => { for (let i = from; i <= to; i++) m.rounds[i] = area.value.replace(/\n/g, ' '); }, id, false); show(); }});
  show();
  const press = e => {
    if (e.target.matches('textarea,select,input') || e.ctrlKey || e.metaKey || e.altKey || e.target.closest('.menu') || !plain(code())) return;
    const key = keyboard(keys).find(k => k[2] && k[2] === e.code), n = /^Digit([1-4])$/.exec(e.code)?.[1];
    if (key) addAct(e.shiftKey && key[0] === 'skill' ? 'skill[hold=1]' : e.shiftKey && key[0] === 'burst' ? 'burst?' : key[0]); else if (n && keys[n - 1]) addTurn(keys[n - 1]); else if (e.key === 'Backspace') back(); else return;
    e.preventDefault();
  };
  return h('section', {class: 'card round', id: id + '-box', tabindex: '0', 'aria-label': from === to ? T('Round {0}', from + 1) : T('Rounds {0}–{1}', from + 1, to + 1), onkeydown: press}, h('div', {class: 'row spread'}, h('h3', {}, from === to ? T('Round {0}', from + 1) : T('Rounds {0}–{1}', from + 1, to + 1), ' ', mark),
    h('div', {class: 'row'}, code().trim() && plain(code()) && tool('bin', T('Clear the round'), () => { spots[id] = null; put(v => v.splice(0)); }, {id: id + '-clear', class: 'risky'}), from === to && from < 5 && act('copy', T('Copy to the rounds below'), () => change(m => { for (let i = from + 1; i < 6; i++) m.rounds[i] = m.rounds[from]; }), 'quiet'))), box, area,
  simple && h('div', {class: 'keys', role: 'group', 'aria-label': T('Add to the round')}, h('div', {class: 'key-characters'}, keys.map((k, i) => h('button', {type: 'button', id: `${id}-k${i}`, title: T('A turn of {0}, key {1}', character(k).name, i + 1), 'aria-label': T('A turn of {0}, key {1}', character(k).name, i + 1), style: tint(k, keys), onclick: () => addTurn(k)}, face(k, 'round'), icon('plus')))),
    keyboard(keys).map(([a, t], i) => h('button', {type: 'button', id: `${id}-p${i}`, class: 'key', title: sign(a)[1], 'aria-label': sign(a)[1], onclick: () => addAct(a)}, t.length === 1 ? T(t) : t)), tool('undo', T('Remove the last action'), back, {id: id + '-back'})));
}

// ---------------------------------------------------------------------------------------------
// Several rotations of the team

const sides = new Map(); // damage of rotations that were played: the mean, or nothing if it cannot be played
const sideOf = i => { const r = ed.model.rotations[i]; return r.rounds ? {...ed.model, rounds: r.rounds} : ed.model; };
const sideKey = (m, lag) => flat(played(m)) + lag;
/** Everything that belongs to the rotation on the screen starts anew with another one. */
function turnTo(f) {
  for (const k in spots) delete spots[k];
  ed.writing = false;
  change(f);
}
/** The name for the tab, which says “Rotation” already. */
const rotationShort = m => { const {name} = m.rotations[chosenOf(m)], word = T('Rotation') + ' '; return name.startsWith(word) ? name.slice(word.length) : name; };
/** The rotations to choose from; for a team with one, only the button that adds another. */
function rotationPicker() {
  const e = ed, m = e.model, list = m.rotations, now = chosenOf(m);
  const add = b => {
    const others = (stacks().find(s => s.id === teamId(m.characters.map(x => x.key)))?.v || []).filter(x => x.id !== e.id && x.model.rounds.length);
    openMenu(b.currentTarget, [...m.rounds.some(c => c.trim()) ? [{icon: 'copy', text: T('A copy of this one'), on: () => turnTo(m => addRotation(m, [...m.rounds]))}] : [], {icon: 'plus', text: T('An empty one'), on: () => turnTo(m => addRotation(m, Array(6).fill('')))},
      ...others.length ? [null, T('From your other variants'), ...others.map(x => ({text: x.name, note: x.rating ? int(x.rating.mean) : '', on: () => turnTo(m => addRotation(m, unpack(x.model).rounds))}))] : []], {label: T('Add a rotation')});
  };
  const more = b => openMenu(b.currentTarget, [{icon: 'pencil', text: T('Rename'), on: () => askName(T('Rotation name'), list[now].name, 60, name => { if (ed === e) change(m => { m.rotations[chosenOf(m)].name = name; }); })},
    {icon: 'bin', text: T('Delete'), bad: true, on: () => {
      const {name} = list[now], names = list.map(r => r.name), rounds = [...m.rounds];
      turnTo(m => removeRotation(m, now));
      say(T('Deleted: {0}', name), T('Undo'), () => { if (ed === e) turnTo(m => { m.rotations ||= [{name: names[now ? 0 : 1]}]; const i = Math.min(now, m.rotations.length); m.rotations.splice(i, 0, {name, rounds}); chooseRotation(m, i); }); });
    }}], {label: T('Actions')});
  const plus = (!list || list.length < MOST_ROTATIONS) && h('button', {id: 'ed-rot-add', type: 'button', class: 'quiet', 'aria-haspopup': 'true', onclick: add}, icon('plus'), T('Add a rotation'));
  if (!list) return plus;
  return h('div', {class: 'row rotations'}, h('div', {class: 'row', role: 'group', 'aria-label': T('Rotations of the team')}, list.map((r, i) => h('span', {class: 'rotation-tab'}, h('button', {id: 'ed-rot' + i, type: 'button', class: 'press', title: r.name, 'aria-pressed': String(i === now), onclick: () => { if (i !== now) turnTo(m => chooseRotation(m, i)); }}, h('span', {class: 'cut'}, r.name), h('b', {id: 'ed-side' + i, class: 'num dim'})),
    i === now && tool('dots', T('Rename or delete “{0}”', r.name), more, {id: 'ed-rot-more', 'aria-haspopup': 'true'})))), plus);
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
      out.push({characters: c.characters.map(x => x.key), mean: c.mean, other, here, use: m => { m.rounds = unpack({characters: c.characters, rounds: r.rounds, dry: false}).rounds; if (other && here) handOver(m, other, here); }});
    }
  }
  return out;
}
/** Take only the rotation from a config of the same team: its other rotations and the gear stay. */
function importRotation() {
  const e = ed, names = m => m.characters.map(x => x.key).sort().join();
  takeDialog(T('Import a rotation'), T('It goes into the chosen rotation. The gear and the other rotations stay.'), v => {
    if (ed !== e) return;
    if (names(v.model) !== names(e.model)) throw new Error(T('This is a rotation of another team: {0}.', teamNames(v.model.characters.map(x => x.key))));
    change(m => { m.rounds = unpack(v.model).rounds; });
  });
}
/** Instead of empty rounds: find, write, take a ready one or paste. */
function beginRotation() {
  const e = ed, keys = e.model.characters.map(x => x.key), box = h('div', {class: 'ready'}), way = (cls, art, title, text, on) => h('button', {type: 'button', class: 'way ' + cls, onclick: on}, h('span', {class: 'way-art', 'aria-hidden': 'true'}, art), h('span', {class: 'way-text'}, h('b', {}, title), h('span', {class: 'dim small'}, text)), icon('next'));
  const line = (k, w) => h('span', {class: 'ghost'}, keys.map((_, i) => face(keys[(i + k) % keys.length], 'round')), h('i', {style: `width:${w}px`})), few = keys.slice(0, 2);
  ready4(keys).then(list => {
    if (ed !== e || !list.length) return;
    box.replaceChildren(h('h3', {}, T('Ready rotations from the Base')), h('div', {class: 'ready-list'}, list.map(x => h('button', {type: 'button', class: 'team-line', onclick: () => change(x.use)}, h('span', {class: 'faces'}, x.characters.map(k => face(k, 'round' + (k === x.other ? ' away' : '')))), h('span', {class: 'way-text'}, h('b', {class: 'num'}, int(x.mean), h('span', {class: 'dim small'}, ' DPS')), h('span', {class: 'dim small'}, x.other ? T('{0} takes the turns of {1}', character(x.here).name, character(x.other).name) : T('The same team'))), icon('next')))));
  }).catch(err => say(err.message));
  return h('section', {class: 'card begin'}, h('div', {class: 'begin-in'},
    way('first', [line(0, 84), line(1, 64), line(2, 48)], T('Find a rotation'), T('The search plays thousands of rotations in this browser and keeps the best.'), searchEdited),
    h('div', {class: 'ways'}, way('tall-way', h('span', {class: 'turns'}, few.map((k, i) => h('span', {class: 'turn', style: tint(k, keys)}, face(k, 'round'), (i ? [T('N') + 2, T('C')] : [T('E'), 'Q']).map(t => h('span', {class: 'act'}, t))))), T('Write it myself'), T('Characters and keys, press by press.'), () => { e.writing = true; drawEditor(); $('ed-round0-box')?.focus(); }),
      way('tall-way', h('span', {class: 'turns'}, keys.map(k => h('span', {class: 'turn', style: tint(k, keys)}, face(k, 'round'), h('span', {class: 'act'}, T('E')), h('span', {class: 'act'}, 'Q' + '?')))), T('Everyone uses skill and burst'), T('A simple start to change later.'), () => change(m => { m.rounds = m.rounds.map(() => write(keys.map(k => ({who: k, acts: ['skill', 'burst?']})))); }))),
    way('', icon('download'), T('Paste a gcsim config'), ed.model.rotations ? T('The rotation is taken from its text, the gear stays.') : T('The team and the rotation are taken from its text.'), ed.model.rotations ? importRotation : importHere), box));
}
