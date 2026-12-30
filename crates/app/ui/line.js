'use strict';
// One line for every long calculation: one goes at a time, because each of them takes all the threads. What is asked in place, such as
// "How often to burst", is `quick`: it goes before the runs (a strongest team, a better rotation, "Calculate more"), and the run
// that goes then waits together with its clock. The sign in the header shows what goes now and leads to it.
// A team's own DPS and its timeline are not in the line and never wait. Loaded before those who get in line.

/** `now` goes; `held` is the run paused for a quick one; `waiting` in their order; `ended` are the runs whose end nobody has seen yet.
    One in line: {quick, name(), about(), href, here(), press(), part(), left(), count(), cancelled(), state, pauses}. `href` may be a function.
    `part` is 0..1, `left` is seconds or null, `count` is what to say while the time is not known. Only name and href are needed.
    A quick one that is `long` may be left as a run is, so its end is shown too. */
const line = {now: null, held: null, waiting: [], ended: []};
const lineBusy = () => !!(line.now || line.held || line.waiting.length);

/** Get in line. The answer is true when the turn has come and false when it was cancelled; after true `leaveLine` must follow. */
function enterLine(x) {
  Object.assign(x, {state: 'waiting', spent: 0, pauses: 0, since: 0, gate: null});
  const turn = new Promise(ok => { x.begin = ok; });
  line.waiting.push(x);
  nextInLine();
  return turn;
}
function cancelTurn(x) {
  if (x.state !== 'waiting') return;
  line.waiting = line.waiting.filter(y => y !== x);
  x.state = 'cancelled';
  x.begin(false);
  drawLine();
}
/** The calculation is over. `failed`: it broke; `quiet`: the user has stopped it and needs no word about the end. */
function leaveLine(x, {failed = false, quiet = false} = {}) {
  if (line.now === x) line.now = null;
  if (line.held === x) line.held = null;
  x.spent = lineTime(x);
  x.state = 'over';
  if ((!x.quick || x.long) && !quiet && !x.here?.()) line.ended.unshift(Object.assign(x, {failed}));
  nextInLine();
}
/** A stopped run must not wait for the end of its pause. */
function openGate(x) { x.gate?.open(); x.gate = null; }
function nextInLine() {
  const goes = x => { line.now = x; x.state = 'running'; x.since = performance.now(); };
  if (!line.now?.quick) {
    const first = line.waiting.find(x => x.quick) || !line.now && !line.held && line.waiting[0];
    if (first) {
      if (line.now) {
        const x = line.held = line.now;
        x.spent = lineTime(x);
        x.state = 'paused';
        x.pauses++;
        let open;
        x.gate = Object.assign(new Promise(ok => { open = ok; }), {open});
      }
      line.waiting = line.waiting.filter(x => x !== first);
      goes(first);
      first.begin(true);
    } else if (!line.now && line.held) {
      goes(line.held);
      // a worker that began during the pause has to set its clock too
      line.held.pauses++;
      line.held = null;
      openGate(line.now);
    }
  }
  drawLine();
}
/** Milliseconds one has worked, without its pauses. */
const lineTime = x => x.spent + (x.state === 'running' ? performance.now() - x.since : 0);
/** Between two pieces of work of a run: waits while it is paused. */
async function lineGate(x) { while (x.gate) await x.gate; }
/** The same for a worker whose module counts time itself: after a pause its clock is set back. `now()` is seconds of the run's own clock. */
async function workerGate(x, w, now) {
  await lineGate(x);
  if ((w.pauses ??= x.pauses) === x.pauses) return;
  w.pauses = x.pauses;
  await w.start(clockStart(now()));
}
/** From when a module's clock counts, if it shows this many seconds now. */
const clockStart = secs => performance.timeOrigin + performance.now() - secs * 1000;
/** Do a short work in its turn; nothing if it was cancelled. */
async function inLine(x, work) {
  if (!await enterLine(Object.assign(x, {quick: true}))) return;
  try { return await work(); } finally { leaveLine(x); }
}

// ---------------------------------------------------------------------------------------------
// On the page

/** What one who waits is told: how many will go before it. */
function placeInLine(x) {
  const before = line.waiting.slice(0, line.waiting.indexOf(x)).filter(y => y.quick || !x.quick).length;
  return before ? T('In line, {0} before it', before) : T('Next in line');
}
/** The same as text on the page that stays true while the line moves. */
const inPlace = x => Object.assign(h('span', {class: 'dim line-place'}, placeInLine(x)), {of: x});
const lineHref = x => typeof x.href === 'function' ? x.href() : x.href;
const lineName = x => [x.name(), x.about?.()].filter(Boolean).join(' · ');
const shortLeft = s => s < 60 ? T('< 1 min') : T('{0} min', Math.ceil(s / 60));
/** The sign in the header: what goes now, or the run that has ended and was not looked at. Its parts change in place, so that it keeps the focus. */
function drawLine() {
  const box = $('line');
  if (!box) return;
  line.ended = line.ended.filter(x => !x.here?.());
  const x = line.now || line.ended[0], over = x && x !== line.now, more = line.waiting.length + !!line.held;
  if (!x) box.replaceChildren();
  else {
    const href = lineHref(x), left = over ? null : x.left?.() ?? null, end = over ? x.failed ? T('failed') : T('done') : '', time = over ? end : left === null ? x.count?.() || '…' : shortLeft(left);
    let a = box.firstChild;
    if (a?.of !== x || a.over !== over) {
      const held = a === document.activeElement && !!a;
      a = h('a', {class: 'line-sign' + (over ? ' over' : ''), onclick: () => { x.press?.(); if (over) { line.ended = line.ended.filter(y => y !== x); setTimeout(drawLine, 0); } }}, over ? icon(x.failed ? 'close' : 'check') : h('i', {class: 'ring', 'aria-hidden': 'true'}), h('span', {class: 'cut line-name'}), h('span', {class: 'num line-time'}), h('span', {class: 'num line-more'}));
      Object.assign(a, {of: x, over});
      box.replaceChildren(a);
      if (held) a.focus({preventScroll: true});
    }
    a.setAttribute('href', href);
    a.title = lineName(x);
    a.setAttribute('aria-label', [T('Calculation: {0}', lineName(x)), over ? end : left === null ? x.count?.() : leftText(left), !over && more > 0 && T('waiting in line: {0}', more)].filter(Boolean).join(', '));
    const [name, clock, plus] = [...a.children].slice(1);
    name.textContent = x.name() + (over ? ':' : '');
    clock.textContent = time;
    plus.textContent = !over && more ? '+' + more : '';
    if (!over) a.firstChild.style.setProperty('--part', Math.round(Math.max(0, Math.min(1, x.part?.() || 0)) * 100));
  }
  for (const s of document.querySelectorAll('.line-place')) if (s.of.state === 'waiting') s.textContent = placeInLine(s.of);
  drawWaiting();
}
setInterval(() => { if (line.now) drawLine(); }, 1000);
/** Where the focus goes when its button is gone. */
function focusOn(to) { if (!to) return; if (!to.matches('a,button')) to.tabIndex = -1; to.focus({preventScroll: true}); }
const lineCard = () => h('section', {class: 'card', id: 'line-list', hidden: true});
/** What else waits or is paused, on the page of Search below the runs: a place to find it and to cancel. */
function drawWaiting() {
  drawRuns();
  const box = $('line-list'), list = [line.held, ...line.waiting].filter(x => x && !x.run);
  if (!box) return;
  box.hidden = !list.length;
  const key = [lang, ...list.map(x => x.state + lineHref(x))].join('|');
  if (box.dataset.key === key) return;
  box.dataset.key = key;
  box.replaceChildren(h('h2', {}, T('Waiting in line')), ...list.map(x => h('div', {class: 'row spread'}, h('a', {class: 'link', href: lineHref(x), onclick: () => x.press?.()}, lineName(x)), x.state === 'paused' ? h('span', {class: 'dim'}, T('Paused for a short calculation')) : h('span', {class: 'row'}, inPlace(x), h('button', {type: 'button', 'aria-label': T('Do not start') + ': ' + lineName(x), onclick: () => { cancelTurn(x); focusOn(box.querySelector('button') || $('main').querySelector('h1')); }}, T('Do not start'))))));
}
/** Said under a button that starts a run while another one goes. */
const willWait = () => { const x = [line.now, line.held].find(x => x && !x.quick); return x || line.waiting.some(y => !y.quick) ? T('It will wait in line and start by itself.') + (x ? ' ' + T('Now: {0}.', lineName(x)) : '') : ''; };
addEventListener('beforeunload', e => { if (lineBusy()) e.preventDefault(); });
