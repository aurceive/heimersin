'use strict';
// The colors of a rotation written as text, in the short notation and in gcsl: a name has the color of its character, what cannot be read is
// underlined. A text is cut into pieces {kind, text, who} that together are the same text, letter by letter. Only looks depend on this: the
// meaning is read in stellar.js, and the pieces follow its rules. Uses pieces of stellar.js and base.js when called.
//
// Kinds: name, cast (a skill or a burst), act, times ("3" of "3[N1 CA]"), mark (brackets and signs), arrow, key (if, while), cond, note, bad (cannot be read),
// off (left out because of it), space.

/** The pieces of a text in the short notation. */
function inkOf(text, team) {
  /** Where what belongs to the "?" at `j` ends: a wait or a condition. */
  const asked = j => { WITHIN.lastIndex = j + 1; const e = j + 1 + (WITHIN.exec(text)?.[0].length || 0); return gateEnd(text, e) || e; };
  const out = [];
  let i = 0, who = null, start = true, lost = false, deep = 0;
  const add = (kind, to) => { if (to > i) out.push({kind, text: text.slice(i, to), who}); i = to; };
  const next = () => { start = true; lost = false; who = null; deep = 0; };
  const match = (re, s = text) => { re.lastIndex = i; return re.exec(s); };
  /** Where the step ends: an arrow, a brace or a bar outside brackets. */
  const stepEnd = () => { for (let j = i; j < text.length; j++) { if (/[{}|]/.test(text[j])) return j; if ('[('.includes(text[j])) { const e = closing(text, j); if (e > 0) j = e; continue; } ARROW.lastIndex = j; if (ARROW.test(text)) return j; } return text.length; };
  while (i < text.length) {
    const c = text[i], space = match(deep ? /\s+/y : /[^\S\n]+/y);
    if (space) { add('space', i + space[0].length); continue; }
    if ('{}|'.includes(c)) {
      next();
      add('mark', i + 1);
      const head = c === '{' && match(/\s*(?:if|while)\s+/y);
      if (head) {
        add('key', i + head[0].length);
        const colon = outside(text.slice(i), ':')[0], brace = text.slice(i).search(/[{}]/);
        if (colon >= 0 && (brace < 0 || colon < brace)) { add('cond', i + colon); add('mark', i + 1); } else add('bad', brace < 0 ? text.length : i + brace);
      }
      continue;
    }
    if (!deep) {
      const arrow = match(ARROW);
      if (arrow) { next(); add('arrow', i + arrow[0].length); continue; }
    }
    if (c === '(' && text[i - 1] === ']' && gateEnd(text, i)) { add('mark', gateEnd(text, i)); continue; }
    if (c === '(' && closing(text, i) > 0 && !choiceIn(text.slice(i + 1, closing(text, i)))) { add('note', closing(text, i) + 1); continue; }
    const end = stepEnd();
    if (!deep && !lost && (!i || /[\s\]),;>→⇒⟶|{:–—-]/.test(text[i - 1]))) {
      const words = text.slice(i, end).trim().split(/\s+/).slice(0, 3), n = nameIn(words, team, !start);
      if (n) { who = n[0]; add('name', i + new RegExp(`^\\S+(?:\\s+\\S+){${n[1] - 1}}`).exec(text.slice(i))[0].length); start = false; continue; }
      if (start) { lost = true; add('bad', i + /^[^\s([]*/.exec(text.slice(i, end))[0].length || i + 1); continue; }
    }
    if (lost) { add('off', end > i ? end : i + 1); continue; }
    if ('[('.includes(c)) deep++;
    if ('])'.includes(c)) deep = Math.max(0, deep - 1);
    if ('[]()/:'.includes(c)) { add('mark', i + 1); continue; }
    if (c === '?' || c === '!') { add('mark', c === '?' ? asked(i) : i + 1); continue; }
    const times = match(/\d+\s*[x×]?\s*(?=[[(])|\d+(?=[a-z])/iy);
    if (times) { add('times', i + times[0].length); continue; }
    const word = match(WORD, text.slice(0, end));
    if (word) {
      let to = i + word[0].trimEnd().length;
      for (;;) {
        const e = text[to] === '[' ? closing(text, to) : -1;
        if (text[to] === '!') to++; else if (text[to] === '?') to = asked(to); else if (gateEnd(text, to)) to = gateEnd(text, to); else if (e > 0 && /^\s*[a-z_]+\s*(=|$)/i.test(text.slice(to + 1, e))) to = e + 1; else break;
      }
      add(word[7] || word[8] ? 'cast' : 'act', to);
      continue;
    }
    add('bad', i + (/^[^\s[\](){}|/]+/.exec(text.slice(i, end))?.[0].length || 1));
  }
  return out;
}
/** The pieces of a gcsl text. */
function inkOfGcsl(text) {
  let who = null, cond = false;
  return (text.match(/[a-z_]\w*|\d+(?:\.\d+)?f?|\s+|[^\w\s]/gi) || []).map((s, i, all) => {
    const k = meta.alias[s] || s, inside = all[i - 1] === '.' || cond;
    if (/^(if|while)$/.test(s)) cond = true; else if ('{};'.includes(s)) { cond = false; who = null; }
    if (/^\s/.test(s)) return {kind: 'space', text: s};
    if (/^(if|else|while|for|let|fn|return|switch|case|default|break|continue)$/.test(s)) return {kind: 'key', text: s};
    if (pick[k]) { if (!cond) who = k; return {kind: 'name', text: s, who: k}; }
    return {kind: inside ? 'cond' : /^(skill|burst)$/.test(s) ? 'cast' : /^\w/.test(s) ? 'act' : 'mark', text: s, who};
  });
}
/** The pieces as elements for the page. */
const inked = (list, team) => list.map(x => x.kind === 'space' ? x.text : h('span', {class: 'ink-' + x.kind, style: x.who && ['name', 'cast'].includes(x.kind) && tint(x.who, team)}, x.text));

/** A round to read: in the short notation, or in gcsl if it has no words for it. `team` are the keys in the order of the seals. */
function roundText(code, team) {
  const s = toStellar(sealNames(code, team.map(key => ({key}))), team);
  return s === null ? inked(inkOfGcsl(code), team) : inked(inkOf(s, team), team);
}
/** A field with colors: the letters of the field itself cannot be seen, the same ones lie over it. `paint` has to be called when its text is changed by the page. */
function inkField(attrs, read) {
  const back = h('pre', {'aria-hidden': 'true'}), area = h('textarea', {...attrs, oninput: e => { paint(); attrs.oninput?.(e); }});
  // the last line is empty after a new line, and a `pre` would not show it
  const paint = () => back.replaceChildren(...read(area.value), '\n');
  return {box: h('div', {class: 'ink-field'}, area, back), area, paint};
}
/** The pieces of a text with their places. */
const placed = pieces => { let at = 0; return pieces.map(p => ({...p, at, end: at += p.text.length})); };
/** A place inside a word moves to its end; `past(piece)` tells of what else is not to be cut. What stands in "Q?/N3" stays together. */
function outOfWord(pieces, at, past = () => false) {
  for (const [n, p] of pieces.entries()) if (p.kind !== 'space' && p.at < at && at < p.end || ['key', 'cond'].includes(p.kind) && p.at <= at && at <= p.end || past(p, at)) at = ['key', 'cond'].includes(p.kind) ? (pieces.slice(n).find(x => x.kind === 'mark') || p).end : p.end;
  // "2" belongs to the brackets after it, and "?" or "(odd)" to those before
  for (const p of pieces) if (p.kind === 'times' && p.end === at) return p.at;
  for (const [n, p] of pieces.entries()) if (p.at === at && p.kind === 'mark' && /^[?(]./.test(p.text + ' ') && p.text !== '(' && pieces[n - 1]?.text.endsWith(']')) at = p.end;
  for (;;) {
    const n = pieces.findIndex(p => p.at === at), slash = pieces[n]?.text === '/' ? n : pieces[n - 1]?.text === '/' ? n - 1 : -1;
    if (slash < 0 || !pieces[slash + 1]) return at;
    at = pieces[slash + 1].text === '[' ? outOfBrackets(pieces, pieces[slash + 1].end) : pieces[slash + 1].end;
  }
}
/** A place inside "2[CA D](odd)" moves to its end: neither a name nor a block can stand there. */
function outOfBrackets(pieces, at) {
  const step = p => p.kind !== 'mark' ? 0 : /^[[(]$/.test(p.text) ? 1 : /^[\])]$/.test(p.text) ? -1 : 0;
  let deep = 0;
  for (const p of pieces) if (p.end <= at) deep += step(p);
  if (deep <= 0) return at;
  for (const [n, p] of pieces.entries()) if (p.at >= at && (deep += step(p)) <= 0) { let e = p.end; for (const q of pieces.slice(n + 1)) { if (q.kind !== 'mark' || !/^[?(]./.test(q.text) && q.text !== '?') break; e = q.end; } return outOfWord(pieces, e); }
  return pieces.at(-1).end;
}
