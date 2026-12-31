'use strict';
// A round as a tree, and the short notation for it, both ways. The notation began as that of Stellar Optimizer and has grown its own conditions, waits and rounds. The gcsl text of a round stays the only thing that is
// stored: the Stellar text is made from it when it is shown. What the notation means was read from the program's own description of
// it (v2.0.17, 2026-12-29); the code is ours. Loaded before edit.js and uses pieces of base.js when called.
//
// A tree is a list of {who, acts}, {wait: frames}, {call: text}, {when: condition, then: tree, els: tree} and {loop: condition, body: tree}.

const BRANCHES = ['then', 'els', 'body'];
const branchesOf = x => BRANCHES.filter(b => x[b]);

/** The tree of a gcsl round, or null if it holds something else, such as a variable or a function. */
function treeOf(code) {
  let i = 0;
  const bad = () => { throw new SyntaxError(); };
  const until = stops => { let j = i, deep = 0; for (; j < code.length && (deep || !stops.includes(code[j])); j++) deep += '[('.includes(code[j]) - ')]'.includes(code[j]); const s = code.slice(i, j).trim(); i = j; return s; };
  const block = () => { if (code[i] !== '{') bad(); i++; const v = list(true); i++; return v; };
  const when = () => {
    const cond = until('{};');
    if (!cond) bad();
    const x = {when: cond, then: block(), els: []}, m = /^\s*else\b\s*(if\b)?/.exec(code.slice(i));
    if (m) { i += m[0].length; x.els = m[1] ? [when()] : block(); }
    return x;
  };
  const list = inner => {
    const out = [];
    let open = false; // the last turn ends with an action that is played under a cooldown, so what follows belongs to it
    const add = (x, still) => { if (x.who && out.at(-1)?.who === x.who && (still || open)) out.at(-1).acts.push(...x.acts); else out.push(x); open = still; };
    for (;;) {
      while (/[\s;]/.test(code[i] || '')) i++;
      if (i >= code.length) { if (inner) bad(); return out; }
      if (code[i] === '}') { if (!inner) bad(); return out; }
      const m = /^(if|while)\b/.exec(code.slice(i));
      if (m) {
        i += m[0].length;
        if (m[1] === 'if') { const x = when(), one = gated(x); add(one || x, !!one); } else { open = false; const loop = until('{};'); if (!loop) bad(); out.push({loop, body: block()}); }
        continue;
      }
      const s = until(';{}'), pause = /^wait\(\s*(\d+)\s*\)$/.exec(s);
      if (code[i] === '{' || /^(let|fn|for|switch|return|break|continue|else)\b|^\w+\s*=/.test(s)) bad();
      if (pause) add({wait: +pause[1]}, false);
      else if (/^\w+\(.*\)$/.test(s)) add({call: s}, false);
      else { const n = s.search(/\s/); add({who: real(n < 0 ? s : s.slice(0, n)), acts: n < 0 ? [] : s.slice(n + 1).split(/,(?![^[]*\])/).map(a => a.trim()).filter(Boolean)}, false); }
    }
  };
  try { return list(false); } catch (e) { if (e instanceof SyntaxError) return null; throw e; }
}
/** `if .nefer.burst.ready && .nilou.skill.cd > 30 { nefer burst; }` as one action of a turn, `burst?(.nilou.skill.cd > 30)`, and `if round == 3 { nefer attack:3; }` as `attack(3):3`; or nothing. */
function gated(x) {
  const r = readyOf(x.when), [t] = x.then, a = t?.acts?.length === 1 && partsOf(t.acts[0]), only = !r && gateIn(x.when);
  if (only) return !x.els.length && x.then.length === 1 && a && !a.gate && (!a.soft || a.time) && (a.n === 1 || a.w === 'attack') ? {who: t.who, acts: [joinParts({...a, gate: only})]} : null;
  if (!r?.gate || x.els.length || x.then.length !== 1 || !a || a.w !== r.w || a.soft || a.n > 1 || !x.when.startsWith(`.${t.who}.`)) return null;
  return {who: t.who, acts: [joinParts({...a, soft: true, gate: r.gate})]};
}
/** The other way: a turn as gcsl has it, in pieces around such actions. */
function ungated(x) {
  if (!x.acts?.some(a => partsOf(a)?.gate)) return [x];
  const out = [];
  for (const a of x.acts) { const p = partsOf(a); if (p?.gate) out.push({when: p.time ? onlyOf(p.gate) : gateOf(x.who, a), then: [{who: x.who, acts: [p.time ? joinParts({...p, gate: ''}) : firmOf(a)]}], els: []}); else if (out.at(-1)?.who) out.at(-1).acts.push(a); else out.push({who: x.who, acts: [a]}); }
  return out;
}
function codeOf(turns) {
  const tree = turns.flatMap(ungated);
  const one = x => x.who ? `${x.who} ${x.acts.join(', ')}`.trim() : x.wait != null ? `wait(${x.wait})` : x.call ?? (x.loop ? `while ${x.loop} ${braces(x.body)}` : `if ${x.when} ${braces(x.then)}${x.els.length ? ' else ' + braces(x.els) : ''}`);
  const braces = v => { const s = codeOf(v); return s ? `{ ${s}${s.endsWith('}') ? '' : ';'} }` : '{ }'; };
  return tree.map((x, i) => one(x) + (i === tree.length - 1 ? '' : branchesOf(x).length ? ' ' : '; ')).join('');
}
/** Every turn of a tree, those under conditions too. */
const turnsIn = tree => tree.flatMap(x => x.who ? [x] : branchesOf(x).flatMap(b => turnsIn(x[b])));
const regate = (x, g) => x && {...x, acts: x.acts.map(a => { const p = partsOf(a); return p?.gate ? joinParts({...p, gate: g(p.gate)}) : a; })};
/** The tree with other turns: `f(turn)` gives the new turn or nothing, `g(condition)` the new condition. */
const mapTree = (tree, f, g = c => c) => tree.map(x => x.who ? regate(f(x), g) : x.loop ? {loop: g(x.loop), body: mapTree(x.body, f, g)} : x.when ? {when: g(x.when), then: mapTree(x.then, f, g), els: mapTree(x.els, f, g)} : x).filter(Boolean);
// Rounds that an action is played in: "odd", "even" or a list, "1+4". In gcsl they are a condition on `round`, 1 to 6, which the program counts (crates/base/src/model.rs).
const LISTED = {'1+3+5': 'odd', '2+4+6': 'even'}, EVEN = {odd: 'is_even(round) == 0', even: 'is_even(round)'};
const roundsIn = t => t === 'odd' ? [1, 3, 5] : t === 'even' ? [2, 4, 6] : t.split('+').map(Number);
const roundsNamed = list => { const t = [...new Set(list)].sort().join('+'); return LISTED[t] || t; };
/** Those rounds as they are typed, "odd" or "1,4", or nothing. */
const readRoundList = s => /^\s*(odd|even)\s*$/i.exec(s)?.[1].toLowerCase() || {нечёт: 'odd', чёт: 'even'}[s.trim().toLowerCase().replace(/ет$/, 'ёт')] || (/^\s*[1-6](\s*,\s*[1-6])*\s*$/.test(s) ? roundsNamed(s.split(',').map(Number)) : '');
const roundsText = t => t.replaceAll('+', ',');
const isRounds = t => /^(odd|even|[1-6](\+[1-6])*)$/.test(t);
const roundsCondition = t => EVEN[t] || roundsIn(t).map(n => `round == ${n}`).join(' || ');
/** The rounds that a condition of gcsl asks for, or nothing. */
const roundsOf = c => { if (c === EVEN.odd) return 'odd'; if (c === EVEN.even) return 'even'; const v = c.split(' || ').map(x => /^round == ([1-6])$/.exec(x)?.[1]); return v.every(Boolean) ? roundsNamed(v.map(Number)) : ''; };
/** What stands after "ready &&" as the action has it, and back. A list has brackets of its own there. */
const gateIn = c => restOf(c) ? c : roundsOf(c.replace(/^\((.*)\)$/, '$1'));
/** The condition of gcsl for a gate alone, without "ready". */
const onlyOf = g => isRounds(g) ? roundsCondition(g) : g;
const gateOut = g => { const c = onlyOf(g); return c.includes('||') ? `(${c})` : c; };
/** A condition that asks if an action is ready: {who, w, time, gate}, `time` if it waits for it, ".x.burst.ready?1", `gate` if a cooldown has to last too or only some rounds count; or nothing. */
const readyOf = c => { const [, who, w, time = '', more = ''] = /^\.(\w+)\.(skill|burst|dash)\.ready(?:\?([\d.]+f?)| && (.+))?$/.exec(c) || [], gate = more && gateIn(more); return who && (gate || !more) ? {who: real(who), w, time, gate} : undefined; };
/** The cooldown that has to last, ".nilou.skill.cd > 30": {who, w, f}; or nothing. */
const restOf = c => { const [, who, w, f] = /^\.(\w+)\.(skill|burst)\.cd > (\d+)$/.exec(c) || []; return who && {who: real(who), w, f: +f}; };
/** The condition under which `burst?1`, `burst?(odd)` or `attack(odd):3` is played, and the same action without its "?". */
const gateOf = (who, a) => { const {w, soft, time, gate} = partsOf(a); return gate && !soft ? onlyOf(gate) : `.${who}.${w}.ready${gate ? ' && ' + gateOut(gate) : time ? '?' + time : ''}`; };
const firmOf = a => joinParts({...partsOf(a), soft: false, time: '', gate: ''});
/** Who is on the field when a condition is not met: whoever waited in vain, or the one who was. */
const elseOn = (c, on) => { const r = readyOf(c); return r?.time ? r.who : on; };
/** Frames as the wait after "?": seconds, or frames if they are not whole tenths. */
const secondsOf = t => Math.round(frames(t) / 0.6) / 100;
const timeOf = f => f % 6 ? f + 'f' : String(f / 60);
/** Who is on the field after a tree that starts with `on`; null if it depends on the fight. */
function fieldAfter(tree, on) {
  for (const x of tree) {
    if (x.who) on = x.who;
    else if (x.when) { const a = fieldAfter(x.then, on); on = a === fieldAfter(x.els, elseOn(x.when, on)) ? a : null; } else if (x.loop) on = fieldAfter(x.body, on) === on ? on : null;
  }
  return on;
}

// ---------------------------------------------------------------------------------------------
// Names

const SHORT = {yumemizukimizuki: 'Mizuki', kaedeharakazuha: 'Kazuha', kamisatoayaka: 'Ayaka', kamisatoayato: 'Ayato', raidenshogun: 'Raiden', sangonomiyakokomi: 'Kokomi', kukishinobu: 'Shinobu', kujousara: 'Sara', yaemiko: 'Yae', shikanoinheizou: 'Heizou', aratakiitto: 'Itto'};
const isTraveler = k => /^(lumine|aether|traveler)/.test(k);
/** The name that Stellar reads in any of its languages. */
const stellarName = k => SHORT[k] || (isTraveler(k) ? 'Traveler' : (character(k).en || k).replace(/\(.*?\)/g, '').replace(/[^\p{L}\p{N}]/gu, ''));
const plainWord = s => s.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
/** The ways to write a character: [{words, any}], `any` if one word of it is enough. */
function spellingsOf(k) {
  const c = character(k), split = s => s.replace(/\(.*?\)/g, ' ').split(/[\s·・-]+/).map(plainWord).filter(Boolean);
  return [...[c.en, c.ru, c.name].filter(Boolean).map(s => ({words: split(s), any: true})), ...[k, stellarName(k), ...Object.keys(meta.alias).filter(a => meta.alias[a] === k), ...isTraveler(k) ? ['traveler', 'lumine', 'aether'] : []].map(s => ({words: [plainWord(s)]}))];
}
/** Who `words` name, out of `team`: [character, how many words it took]. Without `exact` the start of a name is enough. */
function nameIn(words, team, exact) {
  for (let n = Math.min(3, words.length); n; n--) {
    if (words.slice(0, n).some(w => /[()[\]{}?!/:]/.test(w))) continue;
    const v = words.slice(0, n).map(plainWord), one = v.join('');
    if (v.some(w => !w)) continue;
    const fits = same => team.filter(k => spellingsOf(k).some(s => n > 1 ? s.words.length >= n && v.every((w, i) => i < n - 1 ? s.words[i] === w : same(s.words[i], w)) : same(s.words.join(''), one) || (s.any || s.words.length === 1) && one.length > 2 && s.words.some(w => same(w, one))));
    const found = fits((a, b) => a === b), near = found.length || exact || one.length < 3 ? found : fits((a, b) => a.startsWith(b));
    if (near.length === 1) return [near[0], n];
  }
}

// ---------------------------------------------------------------------------------------------
// Reading

const PAIRS = {'(': ')', '[': ']', '{': '}'};
/** The place of the bracket that closes the one at `i`, or -1. */
function closing(s, i) {
  const open = [];
  for (let j = i; j < s.length; j++) {
    if (s[j] === '"') { const q = s.indexOf('"', j + 1); if (q > 0) j = q; } else if (PAIRS[s[j]]) open.push(PAIRS[s[j]]); else if (s[j] === open.at(-1)) { open.pop(); if (!open.length) return j; }
  }
  return -1;
}
/** Places of `ch` outside brackets. */
function outside(s, ch) {
  const out = [];
  for (let i = 0; i < s.length; i++) if (PAIRS[s[i]]) { const e = closing(s, i); if (e > 0) i = e; } else if (s[i] === ch) out.push(i);
  return out;
}
/** Where the "/" of a choice in round brackets stands, "(Q/N3)"; 0 if the brackets hold a note. */
const choiceIn = v => { const bar = outside(v, '/')[0]; return bar > 0 && new RegExp(`^\\s*[eqd](\\?(${TIME}|\\([^)]*\\))?)?\\s*$`, 'i').test(v.slice(0, bar)) ? bar : 0; };
const TIME = '(?:\\d+(?:\\.\\d+)?|\\.\\d+)f?', WITHIN = new RegExp(`${TIME}(?![\\w.[]|\\((?!\\s*(?:odd|even|(?:не)?ч[её]т)\\s*\\)|\\s*\\d+\\s*[,)]|[^()]*>))`, 'iy');
const ARROW = /-+>|=+>|[→⇒⟶>,;\n]|(?<!\d)[–—](?!\d)|(?<=\s)-(?=\s)/y;
/** Steps between arrows; a block in braces is always a step of its own. */
function stepsOf(s) {
  const out = [];
  let from = 0;
  const cut = to => { if (s.slice(from, to).trim()) out.push(s.slice(from, to).trim()); };
  for (let i = 0; i < s.length;) {
    const end = PAIRS[s[i]] ? closing(s, i) : -1;
    if (s[i] === '{' && end > 0) { cut(i); from = i; i = end + 1; cut(i); from = i; continue; }
    if (end > 0) { i = end + 1; continue; }
    ARROW.lastIndex = i;
    const m = ARROW.exec(s);
    if (m) { cut(i); from = i += m[0].length; } else i++;
  }
  cut(s.length);
  return out;
}

const WORD = /(?:(entry|swap)(?![a-z])|(pu)(?![a-z])|out\s*([\d.]+f?)|w\s*(k)?\s*([\d.]+f?)?|([ht])?(e)|(q)|n\s*(\d+)(?:[-–]n?(\d+))?|(h)?(ca|c)(\d+)?(f)?|([hl])?(p)|(d)|(j))/iy;
/** Where a condition in brackets ends, "(Nilou E>0.5)", "(odd)" or "(1,4)"; 0 if none stands at `j`. It stands right after an action, a group or their "?". Anything else is a note. */
const gateEnd = (s, j) => { const e = s[j] === '(' ? closing(s, j) : -1; return e > 0 && (s.slice(j, e).includes('>') || /^\(\s*(odd|even|(не)?ч[её]т|\d+(\s*,\s*\d+)*)\s*$/i.test(s.slice(j, e))) ? e + 1 : 0; };
/** Brackets that were meant to name rounds but are not a list of them, such as "2-4" or "every 3rd". */
const ROUNDISH = /^\s*(?:(?:odd|even|every|(?:не)?ч[её]т)[^:]*|\d+(?:\s*[-–.,;]\s*\d+)*)\s*$/i;
const REST = /^\(\s*([^()<>]+?)\s+([eq])\s*>\s*(\d+(?:[.,]\d+)?f?|[.,]\d+f?)\s*s?\s*\)$/i;
/** What stands after "?" at `j`: {time, end}. `time` is the wait, "Q?1", or the condition in brackets, "Q?(Nilou E>0.5)", as an action has it; none if a repeat
 * stands there, "Q?2N3", or a note. */
function within(s, j, team, say, act = '') {
  const e = gateEnd(s, j);
  if (e) {
    const rounds = readRoundList(s.slice(j + 1, e - 1));
    if (rounds) return {time: `(${rounds})`, end: e};
    if (/^[\s\d,(]+\)$/.test(s.slice(j, e))) { say(T('{0}: the rounds are from 1 to 6, such as Q(1,4)', act + s.slice(j, e))); return {time: '', end: e}; }
    const all = s.slice(j, e), [, name, key, left] = REST.exec(all) || [], words = name?.split(/\s+/), who = name && nameIn(words, team), f = left && frames(left.replace(',', '.'));
    if (who?.[1] === words?.length && f <= 3600) return {time: `(.${who[0]}.${/e/i.test(key) ? 'skill' : 'burst'}.cd > ${f})`, end: e};
    say(T('{0}: write whose cooldown has to last and how many seconds, such as Q?(Nilou E>0.5)', act + all));
    return {time: '', end: e};
  }
  WITHIN.lastIndex = j;
  const m = WITHIN.exec(s)?.[0], f = m && frames(m);
  if (!m) { if (/^\d+[a-z]/i.test(s.slice(j))) say(T('{0}: the number is read as a repeat. For a wait, put a space after it', s.slice(0, j + 2).trim().split(/\s/).at(-1))); return {time: '', end: j}; }
  if (f >= 1 && f <= 3600) return {time: timeOf(f), end: j + m.length};
  say(T('{0}: the wait is from 1 frame to 60 seconds', '?' + m));
  return {time: '', end: j + m.length};
}
const frames = s => Math.round(/f$/i.test(s) ? parseFloat(s) : parseFloat(s) * 60);
/** Names of settings that differ from those of gcsl. */
const SETTING = {cancel: 'early_cancel', pickup: 'pickup_droplets', stacks: 'counter'};

/** Nefer holds a charged attack, "hCA": without dew she slithers until there is some, at most this many frames. */
const SLITHER = 150;

/** The actions of one step as a piece of a tree. `state` follows the visit: {honor, burst, seals}. */
function readActions(text, who, team, say) {
  const bow = character(who).weapon === 'bow', others = team.filter(k => k !== who), visit = {}, gate = a => gateOf(who, a);
  // pieces: an action {a}, a wait {wait}, a call {call} or a choice {gate, then, els}
  const word = (s, i) => {
    WORD.lastIndex = i;
    const m = WORD.exec(s);
    if (!m) return;
    let j = WORD.lastIndex, soft = false, reset = false, hold = '', only = ''; // `hold` is a wait, `only` a condition as an action has it, "(odd)"
    const set = {};
    for (;; j++) {
      if (s[j] === '?') { soft = true; if (s[j + 1] !== '(') { const t = within(s, j + 1, team, say); if (t.end > j + 1) { hold = t.time; j = t.end - 1; } } } else if (gateEnd(s, j)) { const t = within(s, j, team, say, s.slice(i, j).trim()); if (only) say(T('{0}: only one condition can stand after an action, the last one counts', s.slice(i, t.end).trim())); only = t.time; j = t.end - 1; } else if (s[j] === '!') reset = true;
      else if (s[j] === '[' && closing(s, j) > 0 && /^\s*[a-z_]+\s*(=|$)/i.test(s.slice(j + 1, closing(s, j)))) { const e = closing(s, j), [k, v] = s.slice(j + 1, e).split('=').map(x => x.trim()); set[SETTING[k.toLowerCase()] || k.toLowerCase()] = v ?? '1'; j = e; } else break;
    }
    const raw = s.slice(i, j).trim(), done = (...pieces) => ({pieces: only && pieces.length ? limited(pieces, only) : pieces, end: j});
    const [, swap, pick, out, walk, time, how, skill, burst, n, to, long, charge, spins, finish, high, plunge, dash] = m;
    const act = (w, p = {}, more = '') => { const v = Object.entries({...p, ...set}).map(([k, x]) => `${k}=${x}`).join(','); return {a: w + (v ? `[${v}]` : '') + ((soft || reset) && ['skill', 'burst', 'dash'].includes(w) ? '?' + hold : '') + more}; };
    if (hold && !(skill || burst || dash)) say(T('{0}: only a skill, a burst or a dash can wait to be ready', raw));
    if (swap) return done({a: 'swap'});
    if (pick) return done({call: `pick_up_crystallize("${Object.keys(set)[0] || 'any'}")`});
    if (out || walk || /^w/i.test(m[0])) {
      const f = time ? frames(time) : out ? frames(out) : walk ? 1 : NaN;
      if (!(f > 0 && f <= 3600)) { say(T('{0}: a pause needs a length, such as W1.5 or W90f', raw)); return done(); }
      if (out) say(T('{0}: played as a walk, how far she is from the clouds is not followed here', raw));
      return done(walk && !time ? {a: 'walk'} : out || walk ? {a: `walk[f=${f}]`} : {wait: f});
    }
    if (skill) {
      if (reset) say(T('{0}: played as a skill if it is ready', raw));
      if (set.foresight) { say(T('{0}: played without the order of bonuses', raw)); delete set.foresight; }
      const held = how?.toLowerCase() === 'h', seal = who === 'anastasya' && !held && !how && !set.unseal && visit.burst && others[visit.seals];
      if (held && !visit.burst) visit.honor = true;
      if (seal) visit.seals++;
      return done(act('skill', held && !set.counter && !set.short ? {hold: 1} : seal ? {unseal: seal} : {}));
    }
    if (burst) { if (visit.honor) { visit.burst = true; visit.seals ||= 0; } return done(act('burst')); }
    if (n) {
      const k = to ? to - n + 1 : +n;
      if (!(k > 0 && k <= 20)) { say(T('{0}: write how many hits, such as N3', raw)); return done(); }
      return done(act('attack', {}, `:${k}`));
    }
    if (charge) {
      if (set.ground) { say(T('{0}: played as a plain aimed shot', raw)); delete set.ground; }
      if (who === 'mavuika' && (spins || finish)) return done(act('charge', {}, spins > 1 ? `:${spins}` : ''), ...finish ? [...spins === '3' ? [{a: 'charge[hold=6]'}] : [], {a: 'charge[final=1]'}] : []);
      if (spins || finish) say(T('{0}: played as one charged attack', raw));
      if (long && who !== 'nefer') say(T('{0}: only Nefer holds a charged attack, played as an ordinary one', raw));
      return done(act(bow ? 'aim' : 'charge', long && who === 'nefer' ? {hold: SLITHER} : {}));
    }
    if (plunge) return done(act(high?.toLowerCase() === 'l' ? 'low_plunge' : 'high_plunge'));
    return done(act(dash ? 'dash' : 'jump'));
  };
  /** Pieces that are played only under a condition, "(odd)": one action has it by itself. */
  const limited = (v, only) => {
    const p = v.length === 1 && v[0].a && partsOf(v[0].a), g = only.slice(1, -1);
    return p && !p.gate && (p.n === 1 || p.w === 'attack') ? [{a: joinParts({...p, gate: g})}] : [{gate: onlyOf(g), then: v, els: []}];
  };
  const lead = v => v[0]?.a && ['skill', 'burst', 'dash'].includes(partsOf(v[0].a)?.w);
  const firm = v => [{...v[0], a: firmOf(v[0].a)}, ...v.slice(1)];
  const choice = (v, els) => {
    const p = partsOf(v[0].a);
    // a wait and a condition, "Q?1(odd)/N3": two questions, and the other action is the answer to both
    return p.time && p.gate ? [{gate: onlyOf(p.gate), then: choice([{...v[0], a: joinParts({...p, gate: ''})}, ...v.slice(1)], els), els: JSON.parse(JSON.stringify(els))}] : [{gate: gate(v[0].a), then: firm(v), els}];
  };
  const seq = s => {
    const out = [];
    let i = 0, start = 0; // `start`: the first piece of the word being read, for "EQ/EN2"
    const skip = () => { while (/\s/.test(s[i] || '')) i++; };
    const next = () => { let j = i; skip(); if (s[i] === '/') return true; i = j; return false; };
    /** What stands after "/": brackets or the rest of the word. */
    const fallback = () => {
      i++; skip();
      const e = '[('.includes(s[i] || ' ') ? closing(s, i) : -1;
      if (e > 0) { const v = seq(s.slice(i + 1, e)); i = e + 1; return v; }
      const j = i;
      while (i < s.length && !/\s/.test(s[i])) i = '[('.includes(s[i]) && closing(s, i) > 0 ? closing(s, i) + 1 : i + 1;
      return seq(s.slice(j, i));
    };
    /** A group, `n` times. Under a condition alone, "3[CA D](odd)", all of it is one thing; a "?" asks for each time anew. */
    const group = (n = 1) => {
      const at = i, e = closing(s, i), inside = s.slice(i + 1, e), colon = outside(inside, ':')[0], again = () => seq(colon >= 0 ? inside.slice(0, colon) : inside);
      const before = {...visit};
      let v = again();
      const ask = s[e + 1] === '?', b = e + 1 + ask;
      if (gateEnd(s, b) && !(lead(v) && (ask || partsOf(v[0].a).soft))) {
        const t = within(s, b, team, say, s.slice(at, b));
        i = t.end;
        for (let k = 1; k < n; k++) v.push(...again());
        const els = colon >= 0 ? seq(inside.slice(colon + 1)) : next() ? fallback() : [];
        return t.time ? [{gate: onlyOf(t.time.slice(1, -1)), then: v, els}] : v;
      }
      if (n > 1) { for (const k of Object.keys(visit)) delete visit[k]; Object.assign(visit, before); const out = []; for (let k = 0; k < n; k++) { i = at; out.push(...group()); } return out; }
      let els = colon >= 0 ? seq(inside.slice(colon + 1)) : [], soft = lead(v) && partsOf(v[0].a).soft;
      i = e + 1;
      const j = i;
      skip();
      if (s[i] === '?') { const t = s[i + 1] === '(' ? {time: '', end: i + 1} : within(s, i + 1, team, say); i = t.end; soft = true; if (t.time && lead(v)) v[0] = {...v[0], a: joinParts({...partsOf(v[0].a), soft: true, time: t.time})}; } else i = j;
      if (soft && gateEnd(s, i)) { const t = within(s, i, team, say, s.slice(at, i)); i = t.end; if (t.time && lead(v)) v[0] = {...v[0], a: joinParts({...partsOf(v[0].a), soft: true, gate: t.time.slice(1, -1)})}; }
      if (next()) { els = fallback(); soft = true; }
      if (!soft) return v;
      if (!lead(v)) { say(T('{0}: a group waits for the skill or the burst it begins with', s.slice(0, i).trim())); return v; }
      return choice(v, els);
    };
    for (;;) {
      const from = i;
      skip();
      if (i >= s.length) return out;
      if (i > from || !from) start = out.length;
      if (s[i] === '(' && closing(s, i) > 0) {
        // a note, unless it is a choice, "(Q/N3)"
        const e = closing(s, i), v = s.slice(i + 1, e), bar = choiceIn(v);
        if (bar) { const a = seq(v.slice(0, bar)); out.push(...choice(a, seq(v.slice(bar + 1)))); }
        i = e + 1;
        continue;
      }
      if (s[i] === '[' && closing(s, i) > 0) { out.push(...group()); start = out.length; continue; }
      const times = /^(\d+)\s*[x×]?\s*(?=[[(])|^(\d+)(?=[a-z])/i.exec(s.slice(i));
      if (times) {
        const n = +(times[1] ?? times[2]);
        i += times[0].length;
        if (n < 1 || n > 20) say(T('{0}: repeat from 1 to 20 times', times[0]));
        const at = i;
        for (let k = 0; k < Math.max(1, Math.min(n, 20)); k++) {
          i = at;
          if (s[i] === '[' && closing(s, i) > 0) { out.push(...group(Math.max(1, Math.min(n, 20)))); break; }
          if (s[i] === '(') { const e = closing(s, i); out.push(...seq(s.slice(i + 1, e < 0 ? s.length : e))); i = e < 0 ? s.length : e + 1; } else { while (i < s.length && !/\s/.test(s[i])) i = s[i] === '[' && closing(s, i) > 0 ? closing(s, i) + 1 : i + 1; out.push(...seq(s.slice(at, i))); }
        }
        start = out.length;
        continue;
      }
      const w = word(s, i);
      if (!w) { const j = i; while (i < s.length && !/\s/.test(s[i])) i++; say(T('{0} is not an action, it is left out', s.slice(j, i))); continue; }
      i = w.end;
      out.push(...w.pieces);
      if (next()) {
        let els = fallback();
        const last = out.pop();
        // "EQ/EN2": what both sides begin with is played either way
        const same = out.slice(start);
        if (same.length && same.every((x, k) => JSON.stringify(x) === JSON.stringify(els[k]))) els = els.slice(same.length);
        if (last?.gate && !last.els.length) out.push({...last, els}); else if (last && (lead([last]) || last.a && partsOf(last.a).gate)) out.push(...choice([last], els)); else { if (last) out.push(last); say(T('Only a skill, a burst or a dash can have another action after "/".')); }
      }
    }
  };
  const tree = v => {
    const out = [];
    for (const x of v) {
      if (x.a) { if (out.at(-1)?.who) out.at(-1).acts.push(x.a); else out.push({who, acts: [x.a]}); } else if (x.gate) out.push(x.els.length || x.then.length > 1 || !x.then[0].a || !readyOf(x.gate) ? {when: x.gate, then: tree(x.then), els: tree(x.els)} : {who, acts: [joinParts({...partsOf(x.then[0].a), ...readyOf(x.gate), soft: true})]}); else out.push({...x, by: who});
    }
    return out.reduce((v, x) => { if (x.who && v.at(-1)?.who === x.who) v.at(-1).acts.push(...x.acts); else v.push(x); return v; }, []);
  };
  return tree(seq(text));
}
/** Somebody waits in Stellar, but nobody does in gcsl: whoever has to be on the field for a pause comes out before it. */
function settle(tree, on = null) {
  const out = [];
  for (const x of tree) {
    const {by, ...y} = x;
    if (by && by !== on) { const last = out.at(-1); out.push({who: by, acts: ['swap']}); on = by; }
    if (y.when) { y.then = settle(y.then, on); y.els = settle(y.els, elseOn(y.when, on)); }
    // a loop comes back to its start, so whoever ends it has to be who began it
    if (y.loop) y.body = settle(y.body, fieldAfter(y.body.map(z => z.by ? {who: z.by, acts: []} : z), on) === on ? on : null);
    out.push(y);
    on = fieldAfter([y], on);
  }
  return out;
}
/** Stellar text → {code, notes}: a gcsl round for the team and what was read differently or left out. */
function fromStellar(text, team) {
  const notes = [], lost = [], say = s => { if (!notes.includes(s)) notes.push(s); };
  const clean = text.replace(/[\uFF01-\uFF5E]/g, c => String.fromCharCode(c.charCodeAt(0) - 0xfee0)).replace(/\u3000/g, ' ').replace(/[\u200B-\u200D\u2060\uFEFF]/g, '');
  for (const [all, act, , inside] of clean.matchAll(/([a-z\d\]]+)(\?[\d.]*f?)?\(([^()<>]*)\)/gi)) if (/^(?:[ht]?e|q|d|n\d+|ca?)$|\]$/i.test(act) && ROUNDISH.test(inside) && !gateEnd(`(${inside})`, 0)) say(T('{0}: rounds are written as Q(odd) or Q(1,4)', all));
  for (const [all, act, inside] of clean.matchAll(/([a-z\d\]]+\??)\s+\(([^()<>]*)\)/gi)) if (/^(?:[ht]?e|q|d|j|n\d+|ca?|wk?[\d.]+f?)\??$|\]\??$/i.test(act) && ROUNDISH.test(inside)) say(T('{0}: with a space before the brackets this is only a note. For rounds write {1}', all, `${act}(${inside.trim()})`));
  const block = (s, deep) => {
    const head = /^\s*(if|while)\s+/.exec(s), colon = head && outside(s, ':')[0], cond = colon > 0 && s.slice(head[0].length, colon).trim();
    if (head && !cond) { say(T('{0}: a condition ends with a colon', s.trim().slice(0, 40))); return []; }
    const body = cond ? s.slice(colon + 1) : s, bar = outside(body, '|')[0], then = steps(bar >= 0 ? body.slice(0, bar) : body, deep), els = bar >= 0 ? steps(body.slice(bar + 1), deep) : [];
    if (cond && ROUNDISH.test(cond) && (head[1] === 'while' || !readRoundList(cond))) { say(T('{0}: rounds are written as {if odd: …} or {if 1,4: …}', `{${head[1]} ${cond}:`)); return []; }
    if (cond && head[1] === 'while') { if (els.length) say(T('A loop has nothing after "|", it is left out.')); return [{loop: cond, body: then}]; }
    if (cond) { const only = readRoundList(cond); return [{when: only ? roundsCondition(only) : cond, then, els}]; }
    // without a condition the first skill or burst with "?" decides
    let gate = null;
    const firm = then.map(x => { const i = gate || !x.who ? -1 : x.acts.findIndex(a => { const p = partsOf(a); return p?.soft && ['skill', 'burst', 'dash'].includes(p.w); }); if (i < 0) return x; gate = gateOf(x.who, x.acts[i]); return {...x, acts: x.acts.with(i, firmOf(x.acts[i]))}; });
    if (!gate) { say(T('A block in braces needs a condition, or a skill or a burst with "?" in it.')); return then; }
    return [{when: gate, then: firm, els}];
  };
  const steps = (s, deep = 0) => {
    const out = [], list = [];
    if (deep > 20) return out;
    for (const step of stepsOf(s)) {
      if (step[0] === '{') { if (closing(step, 0) === step.length - 1) list.push({inside: step.slice(1, -1)}); else say(T('A brace is not closed.')); continue; }
      // "Ineffa Q E Columbina E Q": a full name begins a step even without an arrow. Notes before a name are dropped
      const words = step.replace(/^(\([^)]*\)\s*)+/, '').match(/(?:\[[^\]]*\]|\([^)]*\)|\S)+/g) || [];
      if (!words.length) continue;
      const first = nameIn(words, team);
      if (!first) { lost.push(words[0]); continue; }
      let now = {who: first[0], words: []};
      list.push(now);
      for (let i = first[1]; i < words.length;) {
        const n = nameIn(words.slice(i, i + 3), team, true);
        if (n) { list.push(now = {who: n[0], words: []}); i += n[1]; } else now.words.push(words[i++]);
      }
    }
    list.forEach((x, i) => {
      if (x.inside != null) out.push(...block(x.inside, deep + 1));
      else {
        const v = readActions(x.words.join(' '), x.who, team, say);
        // a bare name at the end shows where the rotation repeats
        if (v.length) out.push(...v); else if (!x.words.length && (deep || i < list.length - 1)) out.push({who: x.who, acts: ['swap']});
      }
    });
    return out;
  };
  const code = codeOf(settle(steps(clean)));
  if (lost.length) notes.unshift(T('Not on this team, left out: {0}', [...new Set(lost)].join(', ')));
  if (/\.(yumemizuki)?mizuki\.skill\.ready|while [^{]*\{[^}]*yumemizukimizuki skill\?/.test(code)) say(T('In her stance the skill of Mizuki is always ready here, since it ends the stance. To see that it has reset, write .mizuki.skill.cd == 0'));
  return {code, notes};
}

// ---------------------------------------------------------------------------------------------
// Writing

/** Words with their repeats folded: CA D CA D → 2[CA D]. A group is two words or more, or one word three times. No word in it has "?": at the start of a
    group that would be a choice, which is played whole or not at all, and elsewhere it hides an action that may be left out. Of the ways to fold, the one that
    leaves the fewest words; no group in a group. */
function fold(words) {
  const n = words.length, best = Array(n + 1);
  best[n] = {cost: 0};
  for (let i = n - 1; i >= 0; i--) {
    best[i] = {cost: best[i + 1].cost + 1, size: 1, times: 1};
    // a number after a bare WK would be read as its length
    if (i && /^wk?$/i.test(words[i - 1])) continue;
    for (let size = 1; i + 2 * size <= n && !/[?:]/.test(words[i + size - 1]); size++) {
      let times = 1;
      while (times < 20 && i + (times + 1) * size <= n && words.slice(i, i + size).every((w, k) => w === words[i + times * size + k])) times++;
      if (times < (size > 1 ? 2 : 3)) continue;
      const cost = best[i + times * size].cost + size + (/^[DJ]$/.test(words[i]) ? .6 : .5); // a dash or a jump ends a string of attacks, it does not begin one
      if (cost <= best[i].cost) best[i] = {cost, size, times};
    }
  }
  const out = [];
  for (let i = 0; i < n; i += best[i].size * best[i].times) { const {size, times} = best[i], w = words.slice(i, i + size).join(' '); out.push(times > 1 ? `${times}[${w}]` : w); }
  return out;
}
/** The same text with its repeats folded. Names, notes, conditions and what cannot be read stay as they were written. */
function shorten(text, team) {
  let out = '', words = [], gap = '', word = '', deep = 0;
  const end = () => { if (word) words.push(word); word = ''; };
  const flush = () => { end(); out += fold(words.flatMap(w => { const m = /^(\d+)\s*[x×]?\s*\[([^[\]:?]+)\]$/.exec(w); return m && m[1] > 0 && m[1] <= 20 ? Array(+m[1]).fill(m[2].trim().split(/\s+/)).flat() : [w]; })).join(' ') + gap; words = []; gap = ''; };
  for (const {kind, text: s} of inkOf(text, team)) {
    if (deep || ['cast', 'act', 'times', 'mark'].includes(kind)) {
      if (gap && !deep && words.length + !!word === 0) { out += gap; }
      gap = '';
      word += s;
      deep += (s.match(/[[(]/g) || []).length - (s.match(/[\])]/g) || []).length;
    } else if (kind === 'space') { end(); gap += s; } else { flush(); out += s; }
  }
  flush();
  return out;
}

const pause = f => f >= 60 && f % 6 === 0 ? `W${f / 60}` : `W${f}f`;
/** A gcsl round in the short notation, or null if it cannot be written there. */
/** `apart`: a cooldown that has to last goes into a condition of its own, "{if …: …}", instead of "Q?(Nilou E>0.5)". */
function toStellar(code, team, apart = false) {
  const tree = typeof code === 'string' ? treeOf(code) : code;
  if (!tree) return null;
  const no = () => { throw new RangeError(); };
  /** What is written after an action that is played only if ready or under a condition. */
  const softOf = x => { const c = x.gate && restOf(x.gate); return (x.soft ? '?' + (x.time || '') : '') + (c ? `(${stellarName(c.who)} ${c.w === 'skill' ? 'E' : 'Q'}>${timeOf(c.f)})` : x.gate ? `(${roundsText(x.gate)})` : ''); };
  /** Actions of one visit. */
  const words = (who, acts, visit) => {
    const out = [], others = team.filter(k => k !== who), bow = character(who).weapon === 'bow';
    for (let i = 0; i < acts.length; i++) {
      const x = partsOf(acts[i]);
      if (!x) no();
      const set = Object.fromEntries((x.p || '').split(',').filter(Boolean).map(s => s.split('=').map(y => y.trim()))), q = softOf(x);
      const put = (t, n = x.n) => { const v = Object.entries(set).map(([k, y]) => `[${k}=${y}]`).join(''); for (let k = 0; k < n; k++) out.push(t + v + q); };
      if (x.w === 'attack') { let n = x.n; const v = Object.entries(set).map(([k, y]) => `[${k}=${y}]`).join(''); for (; n > 20; n -= 20) out.push('N20' + v + q); out.push(`N${n}${v}${q}`); } else if (x.w === 'skill') {
        const hold = set.hold === '1';
        if (hold) { delete set.hold; if (!visit.burst) visit.honor = true; }
        const due = who === 'anastasya' && visit.burst && !hold ? others[visit.seals] : null;
        if (due && real(set.unseal || '') === due) { visit.seals++; delete set.unseal; put('E'); } else put(hold ? 'hE' : due && !set.unseal ? 'tE' : 'E');
      } else if (x.w === 'burst') { if (visit.honor) { visit.burst = true; visit.seals ||= 0; } put('Q'); } else if (x.w === 'charge' && who === 'mavuika' && !x.p && !x.gate) {
        const hold = acts[i + 1] === 'charge[hold=6]' && x.n === 3, end = acts[i + 1 + hold] === 'charge[final=1]' && (hold || x.n !== 3);
        out.push(`C${x.n}${end ? 'F' : ''}`);
        if (end) i += 1 + hold;
      } else if (x.w === 'aim' && bow || x.w === 'charge' && !bow) { const held = who === 'nefer' && +set.hold === SLITHER; if (held) delete set.hold; put(held ? 'hCA' : 'CA'); }
      else if (x.w === 'walk') { const f = set.f; delete set.f; put(f ? `WK${f}f` : 'WK'); } else if (x.w === 'high_plunge') put('HP'); else if (x.w === 'low_plunge') put('LP'); else if (x.w === 'dash') put('D'); else if (x.w === 'jump') put('J'); else if (x.w === 'swap') put('swap'); else no();
    }
    return out;
  };
  const write = (list, on) => {
    const out = []; // {who, words} or {text}
    let visit = {};
    const step = who => { let x = out.at(-1); if (x?.who !== who) { visit = {}; out.push(x = {who, words: []}); } on = who; return x.words; };
    const single = v => v.length > 1 ? `[${v.join(' ')}]` : v[0];
    const short = v => v.length > 1 ? `[${fold(v).join(' ')}]` : v[0];
    for (const x of list) {
      if (x.who) step(x.who).push(...words(x.who, x.acts, visit));
      else if (x.wait != null || x.call) {
        const shard = x.call && /^pick_up_crystallize\("?(\w+)"?\)$/.exec(x.call)?.[1];
        if (!on || x.call && !shard) no();
        step(on).push(shard ? 'PU' + (shard === 'any' ? '' : `[${shard}]`) : pause(x.wait));
      } else if (x.loop) { out.push({text: `{while ${x.loop}: ${write(x.body, fieldAfter(x.body, on) === on ? on : null)}}`}); on = fieldAfter([x], on); } else {
        const only = roundsOf(x.when), alone = gateIn(x.when), {who: k = alone && ([...x.then, ...x.els].find(y => y.who)?.who || on), w: kind, time, gate = alone} = readyOf(x.when) || {}, flat = v => v.every(y => y.who === k || y.wait != null), first = x.then[0]?.acts?.[0];
        // a choice of one character, "Q?/N3" or "[Q E]?/[N3 N3]"; a pause needs them on the field already
        const own = k && !(apart && gate) && (alone ? x.then.length && (x.then[0].who || on === k) : x.then[0]?.who === k && partsOf(first || '')?.w === kind && !partsOf(first).soft && partsOf(first).n === 1) && flat(x.then) && flat(x.els) && (x.els[0]?.who || !x.els.length || on === k || time);
        if (own) {
          const part = v => { const seen = {...visit}; return v.flatMap(y => y.who ? words(k, y.acts, seen) : [pause(y.wait)]); }, a = part(x.then), b = part(x.els);
          // "[Q? E]" means both or none, so what begins with a "?" cannot stand in brackets under a condition of its own
          if (!alone || a.length > 1 && !a[0].includes('?')) { const w = fold(a); step(k).push((alone && w.length === 1 ? w[0] : single(a)) + softOf({soft: !alone, time, gate}) + (b.length ? '/' + short(b) : '')); visit = {}; continue; }
          if (a.length === 1 && /^[^/()]+$/.test(a[0]) && (!a[0].includes('?') || !b.length)) { step(k).push(a[0] + softOf({gate}) + (b.length ? '/' + short(b) : '')); visit = {}; continue; }
        }
        {
          const then = write(x.then, on), els = write(x.els, elseOn(x.when, on));
          const rest = only && roundsNamed([1, 2, 3, 4, 5, 6].filter(n => !roundsIn(only).includes(n)));
          if (rest && !x.then.length && x.els.length) out.push({text: `{if ${roundsText(rest)}: ${els}}`}); else out.push({text: x.then.length || !x.els.length || time ? `{if ${only ? roundsText(only) : x.when}: ${then}${x.els.length ? ` | ${els}` : ''}}` : `{if !(${x.when}): ${els}}`});
          on = fieldAfter([x], on);
        }
      }
    }
    return out.map(x => x.text ?? `${stellarName(x.who)} ${fold(x.words).join(' ')}`.trim()).join(' -> ');
  };
  try { return write(tree, null); } catch (e) { if (e instanceof RangeError) return null; throw e; }
}

// ---------------------------------------------------------------------------------------------
// The six rounds in one text: it is played in all of them, or an empty line stands between the first round and the text of rounds 2–6. Nothing else can be written:
// what other sets of rounds would mean for the search, the timeline and the measure is not decided (docs/decisions.md).

/** The texts of rounds in a text, cut at empty lines. */
const blocksOf = text => text.split(/\n[^\S\n]*\n\s*/);
/** One text for all the rounds, or two: of the first and of the rest. More empty lines than one are there only for looks. */
const textsIn = text => { const v = blocksOf(text.trim()); return v.length === 2 ? v : [text]; };
const onlyFirst = () => T('Only the first round can be apart, so the empty lines are not taken for the ends of rounds.');
/** Six rounds out of the texts of parts and where they begin. */
const fillRounds = (starts, codes) => Array.from({length: 6}, (_, r) => codes[starts.findLastIndex(x => x <= r)]);
/** Six rounds out of a text, each part read by `read`. */
const spread = (text, read) => { const v = textsIn(text).map(read); return fillRounds(v.map((_, i) => i), v); };
function readRounds(text, team) {
  const notes = blocksOf(text.trim()).length > 2 ? [onlyFirst()] : [];
  return {rounds: spread(text, s => { const r = fromStellar(s, team); for (const n of r.notes) if (!notes.includes(n)) notes.push(n); return r.code; }), notes};
}
/** Equal rounds in a row, cut also where `splits` says: [{from, to}]. */
function partsOfRounds(rounds, splits = new Set()) {
  const out = [];
  rounds.forEach((c, i) => { if (i && c === rounds[i - 1] && !splits.has(i)) out.at(-1).to = i; else out.push({from: i, to: i}); });
  return out;
}
/** Are rounds 2–6 the same? They are not in some old rotations, in configs and where a burst is played every second round. */
const restSame = rounds => rounds.every((c, i) => i < 2 || c === rounds[1]);
/** Six rounds as one text in the short notation, or null if it cannot write one of them. Only for rounds that are `restSame`. */
function rotationText(rounds, team) {
  const text = [...new Set(rounds.slice(0, 2))].map(c => toStellar(c, team));
  return text.includes(null) ? null : text.join('\n\n');
}
/** A tree as round `r` plays it: conditions on the round are decided, waits are gone. `tell` hears about what is written differently, `lose` about what cannot be. */
function inRound(tree, r, tell, lose) {
  const go = list => list.flatMap(ungated).flatMap(x => {
    if (x.who) return [{...x, acts: x.acts.map(a => { const p = partsOf(a); if (!p) lose(a); if (p?.time) tell('wait', '?' + p.time); const held = x.who === 'nefer' && p?.w === 'charge' && /^hold=\d+$/.test(p.p || ''); if (held) tell('held', 'hCA'); return p?.time || held ? joinParts({...p, time: '', p: held ? '' : p.p}) : a; })}];
    if (x.loop) { if (/\bround\b|\?/.test(x.loop)) lose(x.loop); return [{...x, body: go(x.body)}]; }
    if (!x.when) return [x];
    const only = roundsOf(x.when), {who, w, time, gate} = readyOf(x.when) || {}, ready = `.${who}.${w}.ready`;
    if (only) return go(roundsIn(only).includes(r) ? x.then : x.els);
    if (isRounds(gate || '')) return roundsIn(gate).includes(r) ? go([{...x, when: ready}]) : go(x.els);
    if (time) tell('wait', '?' + time);
    else if (gate) { const c = restOf(gate); tell('rest', `?(${stellarName(c.who)} ${c.w === 'skill' ? 'E' : 'Q'}>${timeOf(c.f)})`); } else if (restOf(x.when)) { const c = restOf(x.when); tell('rest', `(${stellarName(c.who)} ${c.w === 'skill' ? 'E' : 'Q'}>${timeOf(c.f)})`); } else if (/\bround\b|\?/.test(x.when)) lose(x.when);
    return [{...x, when: time ? ready : x.when, then: go(x.then), els: go(x.els)}];
  });
  return go(tree);
}
/** The rotation for Stellar Optimizer: {texts, notes, lost}. `texts` are its rotation, or its first rotation and the rest; `lost` is what it has no words for. It plays one text
 * again and again and does not number the rounds, so rounds that differ by turns are written one after another as one longer rotation. */
function forStellar(rounds, team) {
  const notes = [], said = new Set(), note = s => { if (!notes.includes(s)) notes.push(s); }, no = s => { throw new RangeError(s); };
  const tell = (kind, s) => { if (!said.has(s)) { said.add(s); note(kind === 'held' ? T('“{0}” is written as “CA”: waiting for dew has no word there that we know of.', s) : kind === 'wait' ? T('There is no “{0}” there: it is written as “?”, so the action is skipped if it is not ready at once.', s) : T('“{0}” is written as a condition in braces.', s)); } };
  try {
    const trees = rounds.map((c, i) => inRound(treeOf(c) || no(T('variables and functions')), i + 1, tell, no)), same = trees.map(codeOf);
    // the shortest repeat, with the first round apart if it takes that
    const [from, size] = [[0, 1], [1, 1], [0, 2], [0, 3], [1, 2]].find(([from, size]) => same.every((c, i) => i < from + size || c === same[i - size])) || [0, 6];
    if (size > 1) note(size === 6 ? T('All 6 rounds are written in a row as one rotation, because there are no numbers of rounds there.') : T('There are no numbers of rounds there. {0} rounds in a row are written as one rotation, so count its time and the number of rotations accordingly.', size));
    const write = list => toStellar(list.flat(), team, true) ?? no(T('variables and functions'));
    return {texts: [...from ? [write(trees.slice(0, 1))] : [], write(trees.slice(from, from + size))], notes};
  } catch (e) { if (e instanceof RangeError) return {texts: [], notes: [], lost: e.message}; throw e; }
}
/** Is this text a rotation in the short notation for the team? A config, a link and a file are not. */
const notStellar = text => /#take\/|^\s*\{\s*"|\b(char|active|add)\b/.test(text);
const looksStellar = (text, team) => !notStellar(text) && readRounds(text, team).rounds.some(Boolean);
