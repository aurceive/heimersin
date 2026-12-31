'use strict';
// The reference of the rotation: how everything is written, and what a condition can ask about this team, in the words of the game. The words
// for each character are in asks.js; the bonuses come from the fight that has just been calculated. Loaded before edit.js and uses its pieces when called.

const SECOND = 60;
/** What one line of asks.js is as a condition on the character `k`: `.nefer.status.nefer-seeds > 60`. */
function askOf(k, [what]) {
  const kind = /[?~]$/.exec(what)?.[0], name = kind ? what.slice(0, -1) : what, at = name.startsWith('field.') ? '.status.' + name.slice(6) : `.${k}.` + name.replace(/^each\./, 'status.');
  return kind === '?' ? at : /^(status|field|each)\./.test(name) || kind === '~' ? `${at} > ${SECOND}` : name === 'blind_spot' ? `${at} != 0` : name === 'slash.next' ? `${at} == 3` : `${at} > 0`;
}
/** What can be asked about everyone. */
const COMMON = [['skill.cd == 0', 'the skill is off cooldown', 'навык откатился'], ['skill.cd > 60', 'cooldown of the skill', 'откат навыка'], ['skill.charge > 0', 'charges of the skill', 'заряды навыка'], ['burst.ready', 'the burst is ready: off cooldown and there is energy', 'взрыв готов: откатился и хватает энергии'], ['burst.cd > 60', 'cooldown of the burst', 'откат взрыва'], ['energy >= 40', 'energy', 'энергия'], ['onfield', 'is on the field', 'на поле'], ['normal == 1', 'which normal attack is next, from 1', 'какая обычная атака следующая, от 1'], ['hpratio > 0.5', 'share of HP left, from 0 to 1', 'доля оставшегося HP, от 0 до 1'], ['stats.em > 800', 'Elemental Mastery now', 'мастерство стихий сейчас']];
/** What can be asked about the fight. */
const FIGHT = [['round == 3', 'number of the round, 1–6', 'номер круга, 1–6'], ['.stam > 50', 'stamina', 'выносливость'], ['.dew > 0', 'dew for lunar blooms', 'роса для лунной бутонизации'], ['.status.lunarcharged-cloud > 60', 'lunar-charged: the thundercloud', 'лунный заряд: грозовое облако', 5.5], ...[['pyro', 'Pyro', 'Пиро'], ['hydro', 'Hydro', 'Гидро'], ['electro', 'Electro', 'Электро'], ['cryo', 'Cryo', 'Крио'], ['dendro', 'Dendro', 'Дендро'], ['quicken', 'Quicken', 'Стимуляция'], ['frozen', 'Frozen', 'Заморозка']].map(([e, en, ru]) => [`.element.t0.${e} > 0`, 'on the enemy: ' + en, 'на враге: ' + ru])];
const lineOf = (code, en, ru, lasts) => ({code, text: lang === 'ru' ? ru : en, lasts});
/** The bonuses of the fight that can be asked about: those that end. `known` are the conditions already told. */
function bonusAsks(buffs, known) {
  const seen = new Set(), out = [];
  for (const b of buffs || []) {
    if (!b.lasts || seen.has(b.id)) continue;
    const on = b.on || [], holder = on.includes(b.from) ? b.from : on[0], gave = Object.keys(b.range);
    const code = holder ? `.${holder}.status.${b.id} > ${SECOND}` : gave.some(k => k.startsWith('res-')) ? `.debuff.res.t0.${b.id}` : gave.includes('edef') ? `.debuff.def.t0.${b.id}` : null;
    if (!code || known.has(code)) continue;
    seen.add(b.id);
    out.push({from: b.from, code, text: `${bonusName(b)}${gave.length ? ': ' + gives(b.range) : ''}`, lasts: b.lasts / 60, each: on.length > 1});
  }
  return out;
}
/** Everything that can be asked: [[character or null, [{title, lines}]]]. */
function asksOf(keys, buffs) {
  const own = k => (ASKS[k] || []).map(x => ({...lineOf(askOf(k, x), x[1], x[2], x[3]), each: x[0].startsWith('each.')}));
  const known = new Set(keys.flatMap(k => own(k).map(x => x.code))), more = bonusAsks(buffs, known);
  return [...keys.map(k => [k, [{title: 'Talents and constellations', lines: own(k)}, {title: 'Bonuses in this fight', lines: more.filter(x => x.from === k)}, {title: 'What everyone has', lines: COMMON.map(([c, ...x]) => lineOf(`.${k}.${c}`, ...x))}]]),
    [null, [{title: 'Bonuses of the whole team', lines: more.filter(x => !keys.includes(x.from))}, {title: 'The fight and the enemy', lines: FIGHT.map(x => lineOf(...x))}]]].map(([k, parts]) => [k, parts.filter(p => p.lines.length)]);
}

/** How a rotation is written: [title, [[example, what it means]]]. `a` and `b` are the first two of the team, `ka` and `kb` their keys. */
const notationOf = (a, b, ka, kb) => [
  ['Turns', [[`${a} E Q -> ${b} E N3`, 'a name begins a turn, an arrow or a new line ends it'], [`${a} E\n\n${a} E N2`, 'after an empty line: rounds 2–6, if the first round is different']]],
  ['Actions', [['E', 'skill'], ['hE', 'held skill'], ['Q', 'burst'], ['N3', 'three normal attacks'], ['CA', 'charged attack'], ...[ka, kb].includes('nefer') ? [['hCA', 'Nefer waits for dew, up to 2.5 s, and makes the charged attack']] : [], ['D', 'dash'], ['J', 'jump'], ['WK', 'a step'], ['W1.5', 'a pause of 1.5 s'], ['W20f', 'a pause of 20 frames'], ['3[N1 CA]', 'three times in a row']].map(([x, t]) => [`${x === 'hCA' && kb === 'nefer' ? b : a} ${x}`, t])],
  ['Only if it is ready', [[`${a} Q?`, 'a burst if it is ready, otherwise nothing'], [`${a} Q?1`, 'the same, but waits for it up to 1 s'], [`${a} Q?/N3`, 'a burst if it is ready, otherwise three attacks'], [`${a} [Q E]?/[N3 N3]`, 'the same for several actions']]],
  ['Only in some rounds', [[`${a} N3(odd)`, 'in rounds 1, 3 and 5'], [`${a} N3(even)`, 'in rounds 2, 4 and 6'], [`${a} [CA D](1,4)`, 'several actions in rounds 1 and 4'], [`${a} N3(odd)/N2`, 'three attacks in odd rounds, two in the others'], [`${a} Q?(odd)`, 'in odd rounds and only if it is ready']]],
  ['Only while there is time', [[`${a} Q?(${b} E>0.5)`, 'a ready burst while more than 0.5 s of the cooldown of that skill is left']]],
  ['Any other condition', [[`{if .${ka}.burst.ready: ${a} Q | ${b} E}`, 'if it is true, what is before the bar, otherwise what is after it; the bar can be left out'], [`{while .${ka}.skill.cd > 0: ${a} W1f}`, 'again and again while it is true'], [`{if odd: ${a} E | ${b} E}`, 'a condition can also be a round: odd, even or 1,4']]],
];
const GCSL = (ka, kb) => [[`${ka} skill, attack:3; ${kb} burst`, 'a semicolon ends a turn, a comma an action'], [`${ka} skill[hold=1]`, 'held skill'], [`${ka} burst?`, 'only if it is ready'], [`${ka} burst?1`, 'waits for it up to 1 s'], ['wait(20)', 'a pause of 20 frames'], [`if .${ka}.skill.cd == 0 { ${ka} skill; } else { ${kb} burst; }`, 'a condition'], [`while .${ka}.skill.cd > 0 { wait(1); }`, 'again and again while it is true']];

/** The text of the rotation that was written in last, to put a condition there. */
let writtenIn = null;
addEventListener('focusin', e => { if (/^ed-whole-(stellar|gcsl)-\d+$/.test(e.target.id)) writtenIn = e.target.id; });
/** The text `s` with a condition put at the chosen place, and where the caret goes; nothing if it has no place there. In a condition that is being written only the condition is put. */
function withCondition(s, from, to, cond, team) {
  const pieces = placed(inkOf(s, team)), a = outOfBrackets(pieces, from), b = outOfBrackets(pieces, to);
  if (a !== from || b !== to) from = to = b;
  const before = s.slice(0, from), after = s.slice(to), put = (x, caret = x.length) => ({text: before + x + after, from: from + caret});
  if (/\{\s*(if|while)\b[^:{}]*$/.test(before)) return put((/\s$/.test(before) ? '' : ' ') + cond);
  // the braces are a step of their own: who acts has to be said again inside and after them
  const names = inkOf(before, team), end = names.findLastIndex(x => x.kind === 'arrow' || x.kind === 'mark' && /[{}|]/.test(x.text)), who = names.slice(end + 1).find(x => x.kind === 'name')?.text;
  const inside = s.slice(from, to).trim(), named = inside && inkOf(inside, team)[0]?.kind === 'name', name = who && !named ? who + ' ' : '', gap = before && !/\s$/.test(before) ? ' ' : '';
  const goesOn = who && /^\s*[^\s\-=→>{}|,;]/.test(after) && !/^\s*\n/.test(after) && inkOf(after.trim(), team)[0]?.kind !== 'name';
  const head = `${gap}{if ${cond}: ${name}${inside}`;
  return put(`${head}}${goesOn ? ' ' + who + (/^\s/.test(after) ? '' : ' ') : ''}`, head.length);
}

/** The same for gcsl: only where a condition is being written, or around whole statements that are selected. */
function withGcslCondition(s, from, to, cond) {
  const before = s.slice(0, from), inside = s.slice(from, to).trim(), put = (x, caret) => ({text: before + x + s.slice(to), from: from + (caret ?? x.length)});
  if (/\b(if|while)\b[^{};]*$/.test(before)) return put((/\s$/.test(before) ? '' : ' ') + cond);
  if (!inside || !/(^|[;{}])\s*$/.test(before) || !/;$/.test(inside) && !/^\s*(;|$)/.test(s.slice(to)) || !treeOf(inside)) return null;
  const head = `if ${cond} { ${inside}${/[;}]$/.test(inside) ? '' : ';'}`;
  return put(head + ' }', head.length);
}
/** Whether a line has this word: the end of a Russian word changes, so one or two last letters may differ. */
const hasWord = (text, w) => text.includes(w) || w.length > 3 && text.includes(w.slice(0, w.length > 5 ? -2 : -1));

/** The reference. `use(condition)` takes the pressed condition somewhere else than the text of the rotation, `back` returns there. */
function openGuide(view = 'write', {use, back} = {}) {
  const team = ed.model.characters.map(x => x.key), buffs = !trouble(ed.model) && ed.result?.detail?.ribbon.buffs, all = asksOf(team, buffs), short = k => toStellar(`${k} skill`, team).replace(/ E$/, '');
  // only where the caret was put by hand: at the end of a text nobody touched a condition would hold nothing
  const field = !use && writtenIn && $(writtenIn), put = field && !field.readOnly && (/stellar/.test(field.id) ? withCondition : withGcslCondition), at = field && [field.selectionStart, field.selectionEnd];
  const inText = Boolean(put && put(field.value, ...at, 'x', team));
  let query = '';
  const body = h('div', {class: 'guide-body'});
  const take = async code => {
    if (use) return use(code);
    const x = inText && field.isConnected && put(field.value, ...at, code, team);
    if (!x) { await navigator.clipboard.writeText(code); return say(looks.join() === 'blocks' ? T('The condition is copied. Paste it in “Condition or pause”, “Another condition”.') : T('The condition is copied. In the text it is written as {0}', looks.includes('stellar') ? `{if ${code}: …}` : `if ${code} { … }`)); }
    shut();
    field.focus();
    field.select();
    if (!document.execCommand('insertText', false, x.text)) { field.value = x.text; field.dispatchEvent(new Event('input')); }
    const e = $(field.id);
    e?.focus();
    e?.setSelectionRange(x.from, x.from);
  };
  const row = x => h('button', {type: 'button', class: 'ask', onclick: guard(() => take(x.code))}, h('span', {}, x.text, x.lasts && h('span', {class: 'dim'}, ' · ' + T('lasts {0} s', point(String(+x.lasts.toFixed(1))))), x.each && h('span', {class: 'dim'}, ' · ' + T('everyone has it: another name can stand for {0}', /^\.\w+/.exec(x.code)[0]))), h('code', {}, x.code));
  const asks = () => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean), fits = (k, x) => words.every(w => hasWord(`${k ? character(k).name + ' ' + character(k).en : ''} ${x.text} ${x.code}`.toLowerCase(), w));
    const found = all.map(([k, parts]) => [k, parts.map(p => ({...p, lines: p.lines.filter(x => fits(k, x))})).filter(p => p.lines.length)]).filter(x => x[1].length);
    return found.length ? h('div', {class: 'ask-list'}, found.map(([k, parts]) => h('section', {}, h('h3', {}, k ? face(k, 'round') : icon('team'), k ? character(k).name : T('The whole team')), parts.map(p => [h('h4', {class: 'dim small'}, T(p.title)), h('div', {class: 'asks'}, p.lines.map(row))]))))
      : h('p', {class: 'dim'}, T('Nothing was found.'));
  };
  const list = h('div'), fill = () => list.replaceChildren(asks());
  const examples = v => h('dl', {class: 'examples'}, v.map(([x, t]) => [h('dt', {}, h('code', {}, x)), h('dd', {}, T(t))]));
  const [ka, kb = ka] = team, inkedExamples = v => h('dl', {class: 'examples'}, v.map(([x, t]) => [h('dt', {}, h('code', {}, inked(inkOf(x, team), team))), h('dd', {}, T(t))]));
  const draw = () => {
    for (const b of tabs.children) b.setAttribute('aria-pressed', String(b.dataset.view === view));
    if (view === 'write') return body.replaceChildren(h('div', {class: 'guide-cards'}, notationOf(short(ka), short(kb), ka, kb).map(([t, v]) => h('section', {}, h('h3', {}, T(t)), inkedExamples(v))),
      h('section', {}, h('h3', {}, T('Blocks')), h('p', {}, T('Click a round and press 1–4 for a character, then E, Q, N, C, D, J, W. Shift with E holds the skill, Shift with Q plays the burst only if it is ready. Backspace takes the last action back. Turns and actions can be dragged, also into another part of the rotation and from the keys below; with Ctrl a copy is made. While the caret is in the text, a click on a key writes there.'))),
      h('section', {}, h('h3', {}, 'gcsl'), examples(GCSL(ka, kb))),
      h('section', {}, h('h3', {}, T('Rounds')), h('p', {}, T('A rotation is played in all six rounds. If the first round is different, leave an empty line after it: the text below is played in rounds 2–6. Backspace at the start of that text puts them together again.')), h('p', {}, T('In every round each character must use a skill or a burst at least once.')))));
    fill();
    body.replaceChildren(searchField(T('Search: status, cooldown, energy…'), query, s => { query = s; fill(); }), h('div', {class: 'ask-top'},
      h('p', {}, T(use ? 'A press takes the condition.' : !inText ? 'A press copies the condition. To put it into the rotation at once, first select in its text what depends on the condition.' : at[0] === at[1] ? 'A press puts the condition into the rotation, where the caret is.' : 'A press puts the condition into the rotation, around what is selected there.')),
      h('p', {class: 'dim'}, T('A status, a bonus or a cooldown is the time it has left, in frames: 60 is one second. Change the number and the sign as you need: '), h('code', {}, '>'), ' ', h('code', {}, '<'), ' ', h('code', {}, '=='), T('. Several conditions: '), h('code', {}, '&&'), T(' is “and”, '), h('code', {}, '||'), T(' is “or”, '), h('code', {}, '!'), T(' is “not”.')),
      !buffs && h('p', {class: 'dim'}, T('Bonuses from weapons, sets and teammates appear here once the fight is calculated.'))), list);
  };
  const tabs = h('div', {class: 'seg', role: 'group', 'aria-label': T('Reference')}, [['write', 'How to write'], ['ask', 'What a condition can ask']].map(([k, t]) => h('button', {type: 'button', 'data-view': k, onclick: () => { view = k; draw(); }}, T(t))));
  dialog(dialogHead(T('Reference')), !use && tabs, body);
  Object.assign($('dialog'), {className: 'wide-dialog guide', back: back || null});
  draw();
  if (view === 'ask') body.querySelector('input').focus();
}
