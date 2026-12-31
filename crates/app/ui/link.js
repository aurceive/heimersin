'use strict';
// The text of a rotation and its fight timeline are one thing: a key in a round lights up its blocks, a block lights up its key, and a key that
// depends on a condition says in which rounds it was not played. The engine tells which action of the text every press is (`place` in `line`).
// The rounds (rotation.js) and the timeline (timeline.js) do not know each other, they meet here.

/** Every action of the rounds in the order of the text: {round, chip, who, act, inside, asks}. `chip` is the place of its key in the round,
 * `path|number`; `attack:3` stands three times; `inside` if it is under a condition, `asks` if it is played only when ready, as `burst?`.
 * A round that cannot be read as turns only has its actions counted. */
function placesOf(rounds) {
  return rounds.flatMap((code, round) => {
    const tree = treeOf(code), out = [];
    if (!tree) {
      for (const m of code.matchAll(/(?<![.\w])(?:skill|burst|attack|charge|aim|dash|jump|walk|high_plunge|low_plunge|swap)\b(?:\[[^\]]*\])?(?:\?[\d.]*f?)?(?:\s*:\s*(\d+))?/g)) for (let i = +(m[1] ?? 1); i > 0; i--) out.push({round, chip: null});
      return out;
    }
    // `only`: the rounds that the conditions around an action name; it is not missed in the others
    const both = (a, b) => a && b ? a.filter(n => b.includes(n)) : a || b;
    const go = (list, at, inside, only) => list.forEach((x, i) => {
      x.acts?.forEach((a, j) => { const p = partsOf(a); for (let n = p?.n ?? 1; n > 0; n--) out.push({round, chip: `${at}${i}|${j}`, who: x.who, act: p?.w, inside: inside || !!p?.gate, asks: !!p?.soft, only: both(only, isRounds(p?.gate || '') && roundsIn(p.gate))}); });
      const own = x.when && roundsOf(x.when), named = own || x.when && readyOf(x.when)?.gate || '', then = isRounds(named) && roundsIn(named), els = own && [1, 2, 3, 4, 5, 6].filter(n => !then.includes(n));
      for (const b of branchesOf(x)) go(x[b], `${at}${i}.${b}.`, true, both(only, b === 'then' ? then : b === 'els' ? els : null));
    });
    go(tree, '', false, null);
    return out;
  });
}
const span = (a, b) => Array.from({length: Math.max(0, b - a + 1)}, (_, i) => a + i);
/** Why an action was not played at the frame `f`: [why in words, energy, the most energy]; no words if only the fight knows. */
function whyMissed(place, energy, f) {
  if (place.asks && place.act === 'burst') {
    const e = energy?.[place.who], has = e?.steps.findLast(s => s[0] <= f)?.[1] ?? e?.steps[0][1];
    if (e && has < e.max - .05) return [T('not enough energy'), Math.floor(has), e.max];
  }
  return [place.asks && (!place.inside || place.only) ? T('it was not ready') : place.inside && !place.asks ? T('skipped by a condition') : ''];
}

/** The keys of one round by what they are, such as the second skill of a character, so that a key is found again after an edit: Map of name → its key. */
function keysOf(places) {
  const out = new Map(), count = {}, seen = new Set();
  for (const x of places) if (x.chip && !seen.has(x.chip)) { seen.add(x.chip); const a = [x.who, x.act, x.asks].join(' '); count[a] = (count[a] || 0) + 1; out.set(`${a} ${count[a]}`, x.chip); }
  return out;
}

const roundCards = new WeakMap(); // card → {from, to, code()}: the rounds it shows and their text now
// the timeline on the screen: {box, rounds, count, places, played, energy, light(places), relight(), when(place), bring(), close()}; `count` rounds were played, `when` is the frame
// at which a place that was not played would have come
let fightLink = null;
/** What was chosen on the timeline or in the text, to choose it again when the fight is calculated anew: {team, kind, who, name, round, nth}, or {kind: 'key', from, to, key}. */
let lastPick = null;
addEventListener('hashchange', () => { lastPick = null; });
addEventListener('keydown', e => { if (e.key === 'Escape' && linkOn() && lastPick && !document.querySelector('dialog[open], .menu')) { if (lastPick.kind === 'key') keyOff(); else if (e.target.closest?.('.card.round')) fightLink.close(); } });

const linkOn = () => fightLink?.box.isConnected;
/** Remember which rounds a card shows. Under its keys there is a line about the chosen one. */
function asRounds(card, from, to, code) {
  roundCards.set(card, {from, to, code});
  card.append(h('p', {class: 'linked small', role: 'status'}));
  queueMicrotask(relink);
  return card;
}
/** The cards on the screen: [card, {from, to, keys}], where `keys` are those of the text now. */
const shownCards = () => linkOn() ? [...document.querySelectorAll('.card.round')].filter(e => roundCards.has(e)).map(e => { const c = roundCards.get(e); return [e, {...c, keys: keysOf(placesOf([c.code()]))}]; }) : [];
/** The places in the played text of a key by its name, in the rounds of a card. */
function placesBy(key, from, to) {
  const {places} = fightLink;
  return span(from, to).flatMap(r => { const chip = keysOf(places.filter(x => x.round === r)).get(key); return chip ? places.flatMap((x, n) => x.round === r && x.chip === chip ? [n] : []) : []; });
}
const setLit = (e, on) => { e.classList.toggle('lit', on); if (e.hasAttribute('aria-pressed')) e.setAttribute('aria-pressed', String(on)); };
const putOut = () => { for (const e of document.querySelectorAll('.card.round .lit')) setLit(e, false); for (const e of document.querySelectorAll('.card.round .linked')) e.replaceChildren(); };
const keyOff = () => { lastPick = null; putOut(); fightLink?.light([]); };

/** A key was pressed: light up its blocks in every round of its card and say where it was not played. With `off` a second press puts them out. */
function lightKey(e, off) {
  const card = e.closest('.card.round'), c = shownCards().find(x => x[0] === card)?.[1], key = c && [...c.keys].find(x => x[1] === e.dataset.chip)?.[0];
  if (!key) return;
  if (off && e.classList.contains('lit') && lastPick?.kind === 'key') return keyOff();
  fightLink.light([]);
  lastPick = {kind: 'key', from: c.from, to: c.to, key};
  showKey();
}
/** Light up the chosen key and its blocks. */
function showKey() {
  putOut();
  const {from, to, key} = lastPick, [card, c] = shownCards().find(([, c]) => c.from === from) || [], e = c?.keys.has(key) && card.querySelector(`[data-chip="${c.keys.get(key)}"]`), own = placesBy(key, from, to);
  if (!e || !own.length) return keyOff();
  fightLink.light(own);
  setLit(e, true);
  const {places, played} = fightLink, done = [...new Set(own.filter(n => played.has(n)).map(n => places[n].round + 1))];
  const told = [done.length && T(done.length > 1 ? 'played in rounds {0}' : 'played in round {0}', spanList(done)), ...missedWhy(own).told].filter(Boolean).join('; ');
  card.querySelector('.linked').replaceChildren(`${character(places[own[0]].who).name} · ${e.getAttribute('aria-label')}${told && ': ' + told}. `, done.length > 0 && h('button', {type: 'button', class: 'to-fight', onclick: () => fightLink.bring()}, T('Show on the timeline')) || '');
}
/** The rounds in which these places of one key were not played: {rounds: from 1, told: the rounds and why, in words}. */
function missedWhy(own) {
  const {places, played, count, energy, when} = fightLink, by = new Map(), rounds = [];
  for (const r of new Set(own.map(n => places[n].round))) {
    const here = own.filter(n => places[n].round === r);
    if (r >= count || here.some(n => played.has(n)) || places[here[0]].only && !places[here[0]].only.includes(r + 1)) continue;
    const [text, has, max] = whyMissed(places[here[0]], energy, when(here[0])), x = by.get(text) || {rounds: [], has: [], max};
    rounds.push(r + 1);
    x.rounds.push(r + 1);
    if (max) x.has.push(has);
    by.set(text, x);
  }
  return {rounds, told: [...by].map(([text, x]) => T(x.rounds.length > 1 ? 'not played in rounds {0}' : 'not played in round {0}', spanList(x.rounds)) + (text && ': ' + text) + (x.max ? ` (${T('{0} of {1}', x.has.join(', '), int(x.max))})` : ''))};
}
/** Blocks were chosen: light up the keys they come from. A round shown only as text is marked as a whole. */
function lightPlaces(list) {
  putOut();
  if (!linkOn()) return;
  for (const [e, c] of shownCards()) {
    const own = list.filter(n => fightLink.places[n]?.round >= c.from && fightLink.places[n].round <= c.to), keys = [...c.keys].filter(([key]) => placesBy(key, c.from, c.to).some(n => own.includes(n))).map(x => e.querySelector(`[data-chip="${x[1]}"]`)).filter(Boolean);
    for (const x of keys) setLit(x, true);
    if (own.length && !keys.length) for (const x of e.querySelectorAll('.look')) setLit(x, true);
  }
}
const litKey = () => document.querySelector('.card.round .lit');
/** The rounds or the timeline were drawn anew: write on the keys that may be left out in which rounds they were, and light up what was chosen. While the new
 * fight is calculated, the keys that are still there keep what the last one said. */
function relink() {
  for (const x of document.querySelectorAll('.card.round .missed')) x.remove();
  for (const [e, c] of shownCards()) for (const [key, chip] of c.keys) {
    const b = e.querySelector(`[data-chip="${chip}"]`), own = b ? placesBy(key, c.from, c.to) : [], x = fightLink.places[own[0]], v = x && (x.inside || x.asks) && missedWhy(own);
    if (v && v.rounds.length) b.append(h('span', {class: 'missed', title: v.told.join('\n')}, c.from === c.to ? T('not played') : T('not in {0}', spanList(v.rounds))));
  }
  if (!linkOn()) return;
  if (lastPick?.kind === 'key') showKey(); else fightLink.relight();
}
/** Keys that can only be looked at are one stop for Tab; the arrows go from one to another. */
function oneStop(card) {
  const all = () => [...card.querySelectorAll('button.act')];
  all().forEach((e, i) => { e.tabIndex = i ? -1 : 0; });
  card.addEventListener('keydown', e => {
    const v = all(), i = v.indexOf(e.target), to = {ArrowRight: i + 1, ArrowDown: i + 1, ArrowLeft: i - 1, ArrowUp: i - 1, Home: 0, End: v.length - 1}[e.key];
    if (i < 0 || !v[to]) return;
    e.preventDefault();
    v[i].tabIndex = -1;
    v[to].tabIndex = 0;
    v[to].focus();
  });
  card.addEventListener('focusin', e => { if (e.target.matches('button.act')) for (const x of all()) x.tabIndex = x === e.target ? 0 : -1; });
  return card;
}
