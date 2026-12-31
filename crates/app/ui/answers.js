'use strict';
// The questions about one team that are answered beside it, such as "Who else could play": how they are calculated, stopped,
// continued and kept. An answer belongs to the team and not to the open page, so it goes on and stays when another team is
// opened, and the last answers are kept in this browser. Each question registers itself in QUESTIONS; the drawing is its own.
// Loaded before the questions and base.js and uses their pieces when called.

/** By name: {title(arg), box, tab(arg), key(e, arg), stock(e, arg), choice(e), stale, draw, work(run, arg)}. `key` is what the answer depends on in the team and `stock` in the inventory. A kind of question is
    its name with arguments: `rank:furina:weapon`. */
const QUESTIONS = {};
const questionOf = kind => { const [name, ...arg] = kind.split(':'); return [QUESTIONS[name], arg]; };

// ---------------------------------------------------------------------------------------------
// Keeping

const KEPT = {teams: 20, rows: 24, every: 4000}; // `every`: milliseconds between writes while a calculation runs
const answersKey = id => 'answers:' + id;
const keptAnswers = () => Object.keys(localStorage).filter(k => k.startsWith('answers:')).map(k => [k, +(localStorage.getItem(k).match(/^\{"time":(\d+)/)?.[1] || 0)]).sort((a, b) => a[1] - b[1]).map(x => x[0]);
/** Write to the storage of the browser. When it is full, answers make room, the oldest first: never teams or the inventory. */
function putLocal(key, text) {
  for (;;) {
    try { localStorage.setItem(key, text); return true; } catch {
      const old = keptAnswers().find(k => k !== key);
      if (!old) return false;
      localStorage.removeItem(old);
    }
  }
}
const answers = new Map(); // by team: {kind: answer}
/** An answer is {key, stock, by, state, done, all, time, error, choice, data, got}: `state` is running, done, stopped, closed or
    failed, `data` is what the question shows, `got` the fights of an unfinished one. */
function answersOf(id) {
  if (!answers.has(id)) {
    let v = {};
    try { v = JSON.parse(localStorage.getItem(answersKey(id)))?.kinds || {}; } catch { /* unreadable: as if there were none */ }
    // it was running when the page was closed
    for (const a of Object.values(v)) if (a.state === 'running') a.state = 'closed';
    answers.set(id, v);
  }
  return answers.get(id);
}
/** Long lists are cut to the best; what is worn now stays too, the rest is compared with it. */
const shortAnswer = a => a.data?.rows?.length > KEPT.rows ? {...a, data: {...a.data, rows: a.data.rows.filter((r, i) => i < KEPT.rows || r.worn), cut: true}} : a;
let noSpace = false; // said once
function keepAnswers(id) {
  const kinds = Object.fromEntries(Object.entries(answersOf(id)).map(([k, a]) => [k, shortAnswer(a)]));
  if (putLocal(answersKey(id), JSON.stringify({time: Date.now(), kinds}))) keptAnswers().slice(0, -KEPT.teams).forEach(k => localStorage.removeItem(k));
  else tellNoSpace();
}
function tellNoSpace() { if (!noSpace) { noSpace = true; say(T('No space in this browser: this answer lives until the page is closed.')); } }
const keepLocal = (key, text) => { if (!putLocal(key, text)) tellNoSpace(); };
/** The team is deleted, or comes back under another number. */
function moveAnswers(id, to) {
  const v = answersOf(id);
  answers.delete(id);
  localStorage.removeItem(answersKey(id));
  if (to && Object.keys(v).length) { answers.set(to, v); keepAnswers(to); }
  return v;
}
/** Which simulator counted: numbers of different ones are not comparable. */
const engineMark = () => [meta.engine, meta.version, meta.game].join(' ');
/** A short name for a long text (cyrb53). */
function hash(s) {
  let a = 0xdeadbeef, b = 0x41c6ce57;
  for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); a = Math.imul(a ^ c, 2654435761); b = Math.imul(b ^ c, 1597334677); }
  a = Math.imul(a ^ a >>> 16, 2246822507) ^ Math.imul(b ^ b >>> 13, 3266489909);
  b = Math.imul(b ^ b >>> 16, 2246822507) ^ Math.imul(a ^ a >>> 13, 3266489909);
  return (4294967296 * (2097151 & b) + (a >>> 0)).toString(36);
}
const stockMarks = new WeakMap(); // by inventory: a change makes a new one
/** What of the inventory an answer looked at: 'weapons', 'artifacts', 'characters' or nothing. */
function stockMark(part) {
  if (!part) return '';
  const v = stockMarks.get(mine) || stockMarks.set(mine, {}).get(mine);
  return v[part] ||= hash(mine[part].map(part === 'artifacts' ? pieceKey : part === 'weapons' ? x => [x.key, x.refinement, x.level, x.ascension] : x => x.key).join(';'));
}

// ---------------------------------------------------------------------------------------------
// Calculating

const asking = new Set(); // the questions that run or wait in the line (line.js)
const askedNow = (id, kind) => [...asking].find(r => r.e.id === id && r.kind === kind);
/** Why an answer is for something else now, or nothing. */
function whyStale(e, a, [q, arg]) {
  return a.key !== hash(q.key(e, arg)) ? T(q.stale || 'The team has changed since: these numbers are for the earlier version.')
    : a.by !== engineMark() ? T('Counted by an earlier version of the simulator')
    : a.stock !== stockMark(q.stock?.(e, arg)) ? T('Your inventory has changed since: these numbers are for the earlier one.') : '';
}
const canContinue = (e, a, about) => !!a?.got && a.state !== 'done' && !whyStale(e, a, about);
/** Ask a question about the open team. One that was cut short goes on from what it has. */
async function askTeam(kind) {
  const about = questionOf(kind), [q, arg] = about;
  if (askedNow(ed.id, kind)) return;
  /** `got`: by model, [the mean, the gain, its error], or 0 for one that did not finish in time and null for one that cannot be played. `show()` is the answer so far. */
  const run = {e: ed, kind, q, arg, got: {}, done: 0, all: 0, fresh: 0, drawn: 0, stop: false, show: () => null}, href = () => deskLink(run.e.id, q.tab?.(arg));
  run.turn = {quick: true, name: () => q.title(arg), about: () => nameOf(run.e), href, press: () => { landing = q.box; if (location.hash === href()) land(); }, part: () => run.all ? run.done / run.all : 0, left: () => secondsLeft(run), count: () => run.all ? T('{0} of {1}', run.done, run.all) : ''};
  const pressed = document.activeElement?.id === askId(kind, 'go');
  asking.add(run);
  const turn = enterLine(run.turn);
  drawQuestions();
  // the focus goes with the button that took the place of the pressed one
  if (pressed) ($(askId(kind, 'stop')) || $(askId(kind, 'cancel')))?.focus({preventScroll: true});
  if (!await turn) {
    const back = document.activeElement?.id === askId(kind, 'cancel');
    asking.delete(run);
    drawQuestions();
    if (back) $(askId(kind, 'go'))?.focus({preventScroll: true});
    return;
  }
  // the team may have changed while the question waited: it is about the team as it is now
  const e = run.e = ed && ed.id === run.e.id ? ed : run.e, last = answersOf(e.id)[kind], on = canContinue(e, last, about), now = performance.now(), waited = document.activeElement?.id === askId(kind, 'cancel');
  Object.assign(run, {lag: e.lag, key: hash(q.key(e, arg)), stock: stockMark(q.stock?.(e, arg)), by: engineMark(), choice: q.choice?.(e), got: on ? {...last.got} : {}, begun: now, kept: now});
  drawQuestions();
  if (waited) $(askId(kind, 'stop'))?.focus({preventScroll: true});
  let failed;
  try {
    try { await q.work(run, arg); } catch (err) { failed = err; }
    // a new team gets its number when it is saved
    await keepNow(e);
  } finally {
    asking.delete(run);
    leaveLine(run.turn);
  }
  const some = Object.keys(run.got).length > 0;
  if (some || !failed && !run.stop) keepRun(run, failed ? 'failed' : run.stop ? 'stopped' : 'done', failed?.message);
  run.focus ||= document.activeElement?.id === askId(kind, 'stop');
  drawQuestions();
  if (run.focus && ed === e) { const to = $(askId(kind, 'go')) || $(q.box); if (to?.tagName === 'SECTION') to.tabIndex = -1; to?.focus({preventScroll: true}); }
  if (failed && !some) throw failed;
}
function stopAsking(run) {
  if (run.turn.state === 'waiting') return cancelTurn(run.turn);
  run.stop = true;
  run.focus = document.activeElement?.id === askId(run.kind, 'stop');
  redraw(run.kind);
}
function keepRun(run, state, error) {
  const {key, stock, by, choice, done, all, got} = run;
  answersOf(run.e.id)[run.kind] = {key, stock, by, choice, state, done, all, time: Date.now(), error, data: run.show(), ...state !== 'done' && {got}};
  keepAnswers(run.e.id);
}
/** Play the version the others are compared with. */
async function playBase(run, model) {
  const r = await playOne(model, run.lag);
  if (r.error) throw new Error(explain(r.error));
  run.base = r;
}
const round7 = x => +x.toPrecision(7);
/** Play the models until the end or Stop. `out` fills up on the way: {mean, gain: [share, its error]}, null for one that cannot be
    played, nothing for one not reached. What an earlier run has played is not played again. */
async function playFor(run, models, out = []) {
  const left = [], put = (n, v) => { out[n] = v ? {mean: v[0], gain: v.length > 1 ? [v[1], v[2]] : null} : null; };
  models.forEach((model, n) => {
    const id = hash(flat(model));
    if (id in run.got) { put(n, run.got[id]); run.done++; } else left.push({model, n, id});
  });
  progress(run);
  await playMany(left.map(x => x.model), run.lag, () => !run.stop, (i, r, slow) => {
    const {n, id} = left[i];
    put(n, run.got[id] = r ? [r.mean, ...run.base ? versus(r.each, run.base.each) : []].map(round7) : slow ? 0 : null);
    run.done++;
    run.fresh++;
    progress(run);
  });
  return out;
}
/** Seconds to go by the speed of this run, once there is one. */
const secondsLeft = run => { const spent = (performance.now() - run.begun) / 1000; return run.fresh < 4 || spent < 2 ? null : spent / run.fresh * (run.all - run.done); };
const leftText = s => s < 60 ? T('less than a minute left') : T('about {0} min left', Math.ceil(s / 60));
const progressText = run => { const s = secondsLeft(run); return run.all ? T('{0} of {1}', run.done, run.all) + (s === null || run.stop ? '' : ' · ' + leftText(s)) : ''; };
/** The rows are drawn less often than the number, and not under the pointer or the focus: a press must not miss. */
const heldRows = box => box.querySelector('[data-rows]:focus-within') || matchMedia('(hover:hover)').matches && box.querySelector('[data-rows]:hover');
function progress(run) {
  const now = performance.now();
  if (now - run.kept > KEPT.every && run.fresh) { run.kept = now; keepRun(run, 'running'); }
  if (ed?.id !== run.e.id) return;
  const count = $(askId(run.kind, 'count')), box = $(run.q.box);
  if (count) count.textContent = progressText(run);
  if (count && now - run.drawn > 1500 && !heldRows(box)) { run.drawn = now; redraw(run.kind); }
}
/** Everything calculated so far, before the page goes away. */
addEventListener('pagehide', () => { for (const run of asking) if (run.fresh) keepRun(run, 'running'); });

// ---------------------------------------------------------------------------------------------
// On the page

const askId = (kind, what) => `ed-${kind.replaceAll(':', '-')}-${what}`;
function redraw(kind) {
  const was = document.activeElement?.id;
  QUESTIONS[kind.split(':')[0]].draw();
  if (was && document.activeElement?.id !== was) $(was)?.focus({preventScroll: true});
}
const drawQuestions = () => { if ($('editor')) for (const name of Object.keys(QUESTIONS)) redraw(name); };
/** The heading of a question with its buttons, and the answer if there is one: {data, run, old, full, head, notes}. `data` is of the run if it
    has something already, `full` is an answer to the end; `extra` stands before the buttons, `ask` names the first one. */
function askHead(kind, title, extra = null, tag = 'h2', ask = null, main = false) {
  const e = ed, about = questionOf(kind), [q, arg] = about, any = askedNow(e.id, kind), waits = any?.turn.state === 'waiting' && any, run = !waits && any, a = !run && answersOf(e.id)[kind], can = !trouble(e.model) && !e.error, why = a ? whyStale(e, a, about) : run?.key && run.key !== hash(q.key(e, arg)) ? whyStale(e, run, about) : '', on = a && canContinue(e, a, about);
  const tried = a?.all > 0 && T('{0} of {1} tried', a.done, a.all), id = what => askId(kind, what);
  const cut = a && !why && !waits && (a.state === 'stopped' ? a.all ? T('Stopped: {0} of {1} tried', a.done, a.all) : T('Stopped') : a.state === 'closed' ? [T('Interrupted: the page was closed'), tried].filter(Boolean).join(' · ') : a.state === 'failed' ? [T('The calculation failed: {0}', a.error), tried].filter(Boolean).join(' · ') : '');
  const needs = !a || why || a.state !== 'done';
  return {data: run ? run.show() : a?.data, run, old: !!why, full: a?.state === 'done', head: h('div', {class: 'row spread'}, h(tag, {}, title), h('div', {class: 'row'}, extra, run
    ? [h('span', {id: id('count'), class: 'dim num'}, progressText(run)), h('button', {id: id('stop'), type: 'button', disabled: run.stop, onclick: () => stopAsking(run)}, run.stop ? T('Stopping…') : T('Stop'))]
    : waits ? [inPlace(waits.turn), h('button', {id: id('cancel'), type: 'button', onclick: () => stopAsking(waits)}, T('Do not start'))]
    : needs && h('button', {id: id('go'), type: 'button', class: main && 'main', disabled: !can, onclick: guard(() => askTeam(kind))}, icon('sort'), on ? T('Continue') : a ? T('Calculate again') : ask || T('Calculate')))),
  notes: [why && h('p', {class: 'warn small'}, why), cut && h('p', {class: 'small', role: 'status'}, cut), needs && !run && !waits && !can && h('p', {class: 'dim small'}, T('The team cannot be calculated now: the reason is at the top of the page.'))]};
}
let landing = null; // the section of the calculation whose sign was pressed
/** Show the section that the sign in the header was about: at once, and again when the timeline above it has its place. */
function land() {
  const box = landing && $(landing);
  if (!landing || !$('editor') || ed.result || ed.error || trouble(ed.model)) landing = null;
  if (!box) return;
  box.scrollIntoView({block: 'start'});
  box.querySelector('button:not(:disabled)')?.focus({preventScroll: true});
}
