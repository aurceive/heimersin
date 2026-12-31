'use strict';
// What a press on a key under the rounds writes into the text of the rotation, if the caret is there. Each function takes the text, what is selected in it and the
// team, and gives what to replace: {from, to, text}, the caret comes after it; or null if there is nobody to press the key. Uses pieces of ink.js, stellar.js and rotation.js.

/** The name of a character and one of their actions as the short notation has them. */
const nameShort = (who, team) => toStellar(`${who} skill`, team).replace(/ E$/, '');
const actShort = (act, who, team) => toStellar(`${who} ${act === 'attack' ? 'attack:1' : actFor(act, who)}`, team).slice(nameShort(who, team).length + 1);
/** A key pressed in the short notation: `what` is {act}, {who} or {wait}. */
function typeShort(s, a, b, what, team) {
  const pieces = placed(inkOf(s, team)), act = what.act || what.wait != null;
  // at the start of "Nefer E" an action has to come after the name
  if (a === b) a = b = outOfWord(pieces, a, (p, at) => act && p.kind === 'name' && p.at === at);
  if (act && a === b) {
    // "[Q E]?" waits for what it begins with, so nothing comes before that
    const n = pieces.findLastIndex(p => p.end <= a && p.kind !== 'space'), out = pieces[n]?.text === '[' ? outOfBrackets(pieces, a) : 0;
    if (out && pieces.some(p => p.at < out && p.at > a && p.text[0] === '?' && pieces.find(q => q.end === p.at)?.text === ']')) a = b = outOfWord(pieces, pieces[n].at);
  }
  if (!act) { const out = outOfBrackets(pieces, b); if (out !== b || outOfBrackets(pieces, a) !== a) a = b = out; }
  const before = s.slice(0, a), after = s.slice(b), rest = after.trimStart(), step = pieces.filter(p => p.end <= a), cut = step.findLastIndex(p => p.kind === 'arrow' || p.kind === 'mark' && /[{}|]/.test(p.text) || p.kind === 'space' && p.text.includes('\n'));
  const own = step.slice(cut + 1).find(p => p.kind === 'name'), was = step.findLast(p => p.kind === 'name'), last = step.findLast(p => p.kind !== 'space');
  const gapBefore = !before || /[\s[({]$/.test(before) ? '' : ' ', gapAfter = !after || /^[\s\]),;})/|]/.test(after) ? '' : ' ';
  if (act) {
    const who = own || (last?.text === '}' || last?.kind === 'cond' ? was : null);
    if (!who) return null;
    if (a === b && what.act === 'attack' && own && last.end === a && /^N\d$/i.test(last.text) && last.text[1] < 9) return {from: last.at, to: a, text: 'N' + (+last.text[1] + 1) + gapAfter};
    return {from: a, to: b, text: gapBefore + (own ? '' : who.text + ' ') + (what.act ? actShort(what.act, who.who, team) : `W${what.wait}f`) + gapAfter};
  }
  const name = nameShort(what.who, team), open = !last || last.kind === 'arrow' || /^[{|:]$/.test(last.text) || /\n[^\S\n]*$/.test(before);
  // what follows still belongs to the one who acted before
  const begins = rest && placed(inkOf(rest, team))[0], goesOn = own && begins && !['arrow', 'name'].includes(begins.kind) && !/^[}|{\n]/.test(rest) && !/^[^\S\n]*\n/.test(after);
  const joined = rest && !/^[^\S\n]*\n/.test(after) && begins.kind === 'name';
  return {from: a, to: b, text: (open ? gapBefore : gapBefore + '-> ') + name + (goesOn || joined ? '' : gapAfter), ...goesOn && {tail: ` -> ${own.text}${gapAfter}`}, ...joined && {tail: ' -> '}};
}
/** The same in gcsl. */
function typeGcsl(s, a, b, what, team) {
  const stop = (i, set) => { let deep = 0; for (; i < s.length && (deep || !set.includes(s[i])); i++) deep += '[('.includes(s[i]) - ')]'.includes(s[i]); return i; };
  const begin = i => { while (i && !';{}'.includes(s[i - 1])) i--; return i; };
  let from = begin(a), said = s.slice(from, a);
  const fresh = !said.trim();
  if (a === b && !(fresh && what.who)) a = b = stop(a, ',;{}');
  said = s.slice(from, a).trim();
  const who = team.find(k => k === real(said.split(/\s/)[0])), ends = s.slice(0, a).length - s.slice(0, a).trimEnd().length;
  if (a === b) a = b = fresh && what.who ? a : a - ends;
  const next = s.slice(b).trimStart()[0], gap = !s.slice(0, a) || /\s$/.test(s.slice(0, a)) ? '' : ' ';
  if (what.who) {
    if (!said || fresh) return {from: a, to: b, text: gap + what.who, ...next && next !== '}' && {tail: '; '}};
    if (next === ',') return {from: a, to: s.indexOf(',', b) + 1, text: `; ${what.who}`, tail: `; ${who || said.split(/\s/)[0]}`};
    return {from: a, to: b, text: `; ${what.who}`};
  }
  if (what.wait != null) return {from: a, to: b, text: `${said ? ';' : ''}${gap && !said ? gap : said ? ' ' : ''}wait(${what.wait})`, ...next === ',' && {to: s.indexOf(',', b) + 1, tail: `; ${who}`}};
  if (!who) return null;
  const n = /attack(?::(\d))?$/.exec(said), act = what.act === 'attack' ? 'attack:1' : what.act === 'charge' && character(who).weapon === 'bow' ? 'aim' : what.act;
  if (what.act === 'attack' && n) return {from: a - n[0].length, to: a, text: 'attack:' + (+(n[1] || 1) + 1)};
  return {from: a, to: b, text: `${/\s/.test(said) ? ',' : ''} ${act}`};
}
/** The last action before the caret goes away; `N3` becomes `N2`. Nothing if there is none. */
function untype(s, at, gcsl, team) {
  if (gcsl) {
    const m = /(?:,\s*|\s+)?([a-z_]\w*(?:\[[^\]]*\])?(?:\?[\d.]*f?)?(?::(\d+))?)\s*$/.exec(s.slice(0, at));
    if (!m) return null;
    return +m[2] > 1 ? {from: at - m[2].length - (s.slice(0, at).length - s.slice(0, at).trimEnd().length), to: at, text: String(m[2] - 1)} : {from: m.index, to: at, text: ''};
  }
  const pieces = placed(inkOf(s, team)), end = outOfWord(pieces, at), v = pieces.filter(p => p.end <= end), last = v.findLast(p => p.kind !== 'space');
  if (!last || !['cast', 'act', 'name', 'arrow', 'note', 'bad', 'off'].includes(last.kind)) return null;
  // a name goes only when nothing is left to it
  if (last.kind === 'name' && ![undefined, 'arrow'].includes(pieces.find(p => p.at >= end && p.kind !== 'space')?.kind)) return null;
  const n = /^N([2-9])$/i.exec(last.text);
  if (n) return {from: last.at, to: end, text: 'N' + (n[1] - 1)};
  // an arrow goes together with the name it led to
  const arrow = last.kind === 'name' && v.slice(0, v.indexOf(last)).findLast(p => p.kind !== 'space'), begin = arrow?.kind === 'arrow' ? arrow.at : last.at;
  const start = begin - (/\s*$/.exec(s.slice(0, begin))[0].length);
  return {from: start, to: end, text: start && /^[^\s\]),;})/|]/.test(s.slice(end)) ? ' ' : ''};
}
/** A condition, a loop or a pause from the menu: the whole new text and the caret, {text, from}, or null. */
function typeBlock(s, a, b, x, gcsl, team) {
  if (x.wait != null) { const r = (gcsl ? typeGcsl : typeShort)(s, a, b, x, team); return r && {text: s.slice(0, r.from) + r.text + (r.tail || '') + s.slice(r.to), from: r.from + r.text.length}; }
  const cond = x.when || x.loop;
  if (!gcsl) {
    if (a === b) a = b = outOfWord(placed(inkOf(s, team)), a, (p, at) => p.kind === 'cond' && at === p.at);
    const r = withCondition(s, a, b, cond, team), head = `{if ${cond}: `;
    if (!x.loop) return r;
    const inside = r.text.slice(r.text.lastIndexOf(head, r.from) + head.length, r.from);
    if (!inside) return null;
    const at = r.text.lastIndexOf(head, r.from), text = `{while ${cond}: ${inside}${a === b ? 'W1f' : ''}`;
    return {text: r.text.slice(0, at) + text + r.text.slice(r.from), from: at + text.length + 1};
  }
  let at = b;
  for (let deep = 0; at < s.length && (deep || !';{}'.includes(s[at])); at++) deep += '[('.includes(s[at]) - ')]'.includes(s[at]);
  if (s[at] === '{') at++;
  const before = s.slice(0, at), code = codeOf([x]), put = (!before.trim() || /[;{}]\s*$/.test(before) ? (/\s$/.test(before) || !before ? '' : ' ') : '; ') + code;
  return {text: before + put + s.slice(at).replace(/^;/, ''), from: before.length + (x.when ? put.indexOf('{') + 2 : put.length)};
}

/** Who acts where the caret is, or nobody. */
function whoAt(field) {
  const s = field.value.slice(0, field.selectionStart), team = ed.model.characters.map(x => x.key);
  return /gcsl/.test(field.id) ? team.find(k => k === real(s.split(/[;{}]/).at(-1).trim().split(/\s/)[0])) : inkOf(s, team).findLast(p => p.kind === 'name')?.who;
}
/** The text of the rotation that has the focus. */
const textNow = () => { const e = document.activeElement; return /^ed-whole-(stellar|gcsl)-\d+$/.test(e?.id) && !e.readOnly ? e : null; };
/** Put `text` there as if it was typed, so that Ctrl+Z takes it back. */
function typeOver(field, from, to, text, caret) {
  field.focus();
  field.setSelectionRange(from, to);
  if (!document.execCommand(text ? 'insertText' : 'delete', false, text)) { field.setRangeText(text, from, to); field.dispatchEvent(new Event('input')); }
  const e = $(field.id);
  e?.focus();
  e?.setSelectionRange(caret, caret);
}
/** Write what a key means where the caret is: {act}, {who}, {back} or a block of the menu. False if no text has the focus. */
function typeKey(what, field = textNow()) {
  if (!field?.isConnected) return false;
  const team = ed.model.characters.map(x => x.key), gcsl = /gcsl/.test(field.id), {value: s, selectionStart: a, selectionEnd: b} = field;
  if (what.back) { const r = a === b ? untype(s, a, gcsl, team) : {from: a, to: b, text: ''}; if (r) typeOver(field, r.from, r.to, r.text, r.from + r.text.length); return true; }
  if (what.act || what.who) {
    const r = (gcsl ? typeGcsl : typeShort)(s, a, b, what, team);
    if (!r) say(T('Add a character first.')); else typeOver(field, r.from, r.to, r.text + (r.tail || ''), r.from + r.text.trimEnd().length);
    return true;
  }
  const r = typeBlock(s, a, b, what, gcsl, team);
  if (!r) say(T('Add a character first.')); else typeOver(field, 0, s.length, r.text, r.from);
  return true;
}
