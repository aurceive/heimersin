'use strict';
// The rotation search: the window that starts it, the work itself and the page #search that shows it. It runs in this
// browser on workers with the pronoia module (docs/browser.md), in passes of rotation and artifacts in turn. Only what is
// better on the check rolls is kept, and every improvement is saved to My teams at once: stopping loses nothing.
// Loaded before base.js and uses its pieces when called.

/** The searches kept in this browser, the last asked first: {id, key, order, state, …}. `order` is what was asked, {model, name, here,
    into, from: {href, name}, minutes, gear, scratch, carry, lag}; `state` is how it ended: done, stopped, closed or failed.
    `old` holds what an earlier search for the same team has found until the new one has a number of its own. */
let jobs = (() => {
  try {
    return (JSON.parse(localStorage.getItem('rotations')) || []).map(({old, ...j}) => ({...j, ...!j.best && old, state: j.state || 'closed', step: ['Starting'], running: false, stop: false, trying: null, turn: null}));
  } catch { return []; }
})();
/** The one that runs, or the last that did. */
let job = null;
let jobsKept = 0;
function keepJobs(trim = true) {
  jobsKept = performance.now();
  if (trim) trimRuns();
  // one that runs has no end yet, and one that never ran has none: after a reload they are interrupted
  keepLocal('rotations', JSON.stringify(jobs.map(({turn, trying, stop, running, step, ...j}) => ({...j, state: running ? null : j.state, log: j.log.slice(-60)}))));
}
addEventListener('pagehide', () => { if (jobs.some(j => j.running)) { job.elapsed = elapsed(); keepJobs(false); } });
const jobLink = j => '#search/rotation/' + j.id;
const jobShown = () => jobs.find(j => j.id === at().path[2]);
/** The own team it was started from is another one now, by hand or with the inventory. The one that takes the found rotation itself always is. */
const sourceTeam = j => { const href = j.order.from?.href || ''; return href.startsWith('#edit/') ? own.find(x => x.id === at(href).path[1]) : null; };
function sourceChanged(j) {
  const x = !j.order.here && sourceTeam(j), who = m => flat(played({...chosenOnly(m), rounds: j.order.model.rounds}));
  return !!x && who(x.model) !== who(j.order.model);
}
const whyOldJob = j => j.by !== engineMark() ? T('Counted by an earlier version of the simulator') : changedRun(j, sourceChanged) ? T('The team has changed since: these numbers are for the earlier version.') : '';
const foundLost = j => !!j.saved && !own.some(x => x.id === j.saved);
/** What was cut short goes on with the rest of its time. */
const jobGoesOn = j => !j.running && j.turn?.state !== 'waiting' && j.state !== 'done' && !whyOldJob(j) && j.elapsed < j.minutes * 60 - 1;
const gainOf = j => j.start && j.best ? j.best.gain?.[0] ?? j.best.mean / j.start.mean - 1 : null;
/** Is it better than the start by more than the error of the difference? Without a start any number is. */
const surelyBetter = j => !j.start || gainOf(j) > (j.best.gain?.[1] ?? Math.hypot(j.best.se, j.start.se) / j.start.mean);
/** The team it was started from; a team made by the search has ", search" in its name. */
const jobName = j => j.order.from?.name || j.order.name;
const endOfJob = j => j.state === 'closed' ? j.elapsed > 0 ? T('Interrupted: the page was closed') : T('The page was closed before it started') : j.end.length ? tell(j.end) : '';
const form = {minutes: '15', gear: true, scratch: false}; // the last choices
/** A message as a template and its values, so that it follows the language. */
const tell = v => T(...v);
/** Start from a team: `model` and `lag` as they are played. `here`: the found rotation is written into the variant `into()`.
    `from()` tells where the team is: {href, name}. */
function searchDialog({model, name, lag = [0, 10], here, into, from}) {
  const m = chosenOnly(model), shared = several(model) && here;
  const bad = unfit(m);
  if (bad) { say(bad.text); return; }
  const empty = !!trouble(unpack(m)), tag = T(', search'), all = m.characters.every(x => x.own), some = m.characters.some(x => x.own);
  const pickOne = (id, label, list, now, on) => h('label', {}, h('span', {}, label), h('select', {id, onchange: e => on(e.target.value)}, list.map(([v, t]) => h('option', {value: v, selected: v === now}, t))));
  const check = (id, label, on, off, put) => h('label', {class: 'check'}, h('input', {id, type: 'checkbox', checked: on, disabled: off, onchange: e => put(e.target.checked)}), label);
  let carry = 'any', touched = false;
  const who = pickOne('se-carry', T('Main character on the field'), [['any', T('try everyone')], ...m.characters.map(x => [x.key, character(x.key).name])], carry, v => { carry = v; touched = true; });
  // the one who acts longest now
  if (!empty) fight(m, lag).then(d => {
    const t = {};
    for (const r of roundSpans(d)) for (const a of r.acts) t[a.who] = (t[a.who] || 0) + a.till - a.a;
    const k = Object.keys(t).sort((a, b) => t[b] - t[a])[0];
    if (k && !touched) who.querySelector('select').value = carry = k;
  }).catch(() => {});
  let refit = form.gear && !all && !shared;
  const start = guard(async () => {
    const id = here ? await into() : null, source = await from?.();
    shut();
    const j = startSearch({model: {...m, rounds: empty ? [] : m.rounds}, name: here || name.endsWith(tag) ? name : name + tag, here: !!here, into: id, from: source, minutes: +form.minutes, gear: refit, scratch: form.scratch || empty, carry: carry === 'any' ? null : carry, lag});
    go(jobLink(j));
  });
  dialog(dialogHead(empty ? T('Search for a rotation') : T('Find a better rotation')),
    h('p', {class: 'dim'}, T('The search takes this team with its gear and conditions. Weapons and sets stay the same.'), ' ', here ? T('The found rotation is written right into this team.') : T('The result becomes a new variant in My teams, this one does not change.')),
    h('div', {class: 'fields two'}, pickOne('se-minutes', T('Time'), [1, 5, 15, 30, 60, 180].map(n => [String(n), n < 60 ? many(n, 'minute', 'minutes') : many(n / 60, 'hour', 'hours')]), form.minutes, v => { form.minutes = v; }), who),
    check('se-gear', T('Fit artifact stats too') + (some ? ' ' + T('(real artifacts stay as they are)') : '') + (shared ? ' ' + T('(all rotations of the team share them)') : ''), refit, all, v => { refit = v; if (!shared) form.gear = v; }),
    check('se-scratch', T('Search from scratch as well, not only from the current rotation'), form.scratch || empty, empty, v => { form.scratch = v; }),
    h('p', {class: 'dim small'}, T('From scratch, a good answer usually takes 5–15 minutes.')),
    h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: start}, T('Start the search')), h('span', {class: 'dim small'}, willWait())));
}
/** From a saved variant. One without a playable rotation gets the found one. */
function searchOwn(x) {
  searchDialog({model: x.model, name: x.name, lag: x.rating?.lag, here: !!trouble(unpack(x.model)), into: async () => x.id, from: async () => ({href: deskLink(x.id), name: x.name})});
}
/** From the rotation of a Base team that `v` shows, or from its best one. */
function searchBase(s, d, v = view(d)) {
  const name = T('{0}, Base No. {1}', character(v.cur.r.order[0]).name, v.cur.n);
  searchDialog({model: model(v.cur), name, from: async () => ({href: '#base/' + s.id, name})});
}
/** The same team again: what was found before is where the search begins. */
function searchAgain(j) {
  // the team as it is now, if it has changed
  if (changedRun(j, sourceChanged)) return searchOwn(sourceTeam(j));
  const {model, name, lag, here, into, from} = j.order;
  Object.assign(form, {minutes: String(j.minutes), scratch: j.order.scratch && model.rounds.length > 0});
  searchDialog({model, name, lag, here, into: async () => into, from: async () => from});
}

// ---------------------------------------------------------------------------------------------
// The page

const clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
function pageRotation() {
  if (!jobShown()) return [runHead(T('Better rotation')), h('section', {class: 'card none'}, h('h2', {}, T('This run is not in this browser')), empty(T('A run is kept only where it was made. Its result can be shared as a team.'))), askCards()];
  setTimeout(() => { drawSearch(); drawLine(); }, 0);
  return [runHead(T('Better rotation')), h('div', {class: 'split', id: 'search'})];
}
/** The team it was started from. */
function sourceOf(j) {
  const {href, name} = j.order.from || {}, gone = href?.startsWith('#edit/') && !sourceTeam(j);
  return href && h('span', {class: 'dim'}, ...gone ? [T('Started from: {0}', name), ', ', T('deleted since')] : [T('Started from: {0}', '').trim(), ' ', h('a', {id: 'se-from', class: 'link', href}, name)]);
}
/** Where a portrait of a run leads: to the character in the team the run is about, or to the character's own page. */
const runMember = (j, found) => {
  const href = found ? deskLink(found.id) : j.order.from?.href, team = /^#(edit|base)\/[^/?]+/.exec(href || '')?.[0];
  // a team deleted since has no tabs to lead to
  const there = team && !(team.startsWith('#edit/') && !own.some(x => deskLink(x.id) === team));
  return k => there ? team + '/' + (team.startsWith('#base/') ? teamKey(k) : k) : characterHref(k);
};
function drawSearch() {
  const box = $('search'), j = jobShown(), was = document.activeElement?.id;
  if (!box || !j) return;
  if (j.turn?.state === 'waiting') {
    box.replaceChildren(h('section', {class: 'card'}, h('h2', {}, jobName(j)), sourceOf(j), four(j.characters.map(key => ({key})), runMember(j)), h('div', {class: 'row'}, inPlace(j.turn), h('button', {id: 'se-cancel', type: 'button', onclick: () => cancelTurn(j.turn)}, T('Do not start'))), empty(T('It starts by itself. You can open other pages here, but keep this tab open.'))));
    if (was?.startsWith('se-')) $(was)?.focus();
    return;
  }
  const paused = j.turn?.state === 'paused' && !j.stop;
  const total = j.minutes * 60, gain = gainOf(j), found = own.find(x => x.id === j.saved), lost = !j.running && foundLost(j), older = !j.running && j.best && whyOldJob(j), on = jobGoesOn(j), sure = j.best && gain > 0 && surelyBetter(j);
  const note = x => h('tr', {class: x.better && !x.small ? '' : 'dim'}, h('td', {class: 'num'}, clock(x.at)), h('td', {}, tell(x.what), x.error && h('span', {class: 'small', style: 'display:block'}, x.error.length > 1 || x.mean != null ? tell(x.error) : explain(x.error[0]))), h('td', {class: 'num'}, x.mean == null ? '—' : int(x.mean)), h('td', {}, x.small ? T('within the error') : x.better ? T('new best') : ''));
  box.replaceChildren(
    h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h2', {}, jobName(j)), h('span', {class: 'dim'}, [j.dry && T('no starting energy'), j.order?.model.hp && T('the enemy’s HP runs out'), j.lag + '' !== '0,10' && (j.lag[1] ? T('delay {0}–{1} frames', ...j.lag) : T('no input delay'))].filter(Boolean).join(', '))),
      sourceOf(j),
      older && h('div', {class: 'note'}, h('span', {}, older)),
      four(found ? found.model.characters : j.characters.map(key => ({key})), runMember(j, found)),
      h('div', {class: 'progress', role: 'img', 'aria-label': T('{0} of {1}', clock(j.elapsed), clock(total))}, h('i', {style: `width:${j.state === 'done' && !j.running ? 100 : Math.min(100, j.elapsed / total * 100)}%`})),
      h('div', {class: 'row spread'}, h('span', {}, paused ? T('Paused for a short calculation') : j.running ? tell(j.step) : endOfJob(j), j.running && !paused && j.elapsed > total && h('span', {class: 'dim'}, ' ' + T('Time is up, finishing this step.'))), h('span', {class: 'num dim'}, T('{0} of {1}', clock(j.elapsed), clock(total)))),
      j.running && j.trying && h('span', {class: 'dim small num'}, T('Best of this pass so far: about {0}', int(j.trying))),
      j.best && h('div', {class: 'row'}, h('b', {class: 'dps'}, int(j.best.mean)), h('span', {class: 'dim num'}, `± ${int(j.best.se)} DPS`), gain != null && h('span', {class: 'num ' + (sure ? 'good' : 'dim')}, gain > 0 ? T('+{0} over the start', pct(gain)) + (sure ? '' : ', ' + T('within the error')) : j.running ? T('not better than the start yet') : T('nothing better than the start was found'))),
      j.points.length > 1 && climb(j.points, Math.max(j.elapsed, 1)),
      !j.running && gain > 0 && !sure && !j.saved && h('div', {class: 'note calm'}, h('span', {}, T('Too close to the start to tell which is better, so it was not saved to My teams.')), h('button', {id: 'se-keep', type: 'button', onclick: guard(() => keepFound(j))}, T('Save as a new team'))),
      lost && h('div', {class: 'note'}, h('span', {}, T('The team was deleted')), h('button', {id: 'se-keep', type: 'button', onclick: guard(() => keepFound(j))}, T('Save as a new team'))),
      h('div', {class: 'row'}, on && h('button', {id: 'se-on', type: 'button', class: found ? '' : 'main', onclick: () => queueSearch(j, true)}, T('Continue')), found && h('a', {id: 'se-open', class: 'btn' + (j.running ? '' : ' main'), href: deskLink(found.id, 'rotation')}, T('Open the result')),
        !j.running && h('button', {id: 'se-again', type: 'button', onclick: () => searchAgain(j)}, T('Search again')), j.running && h('button', {id: 'se-stop', disabled: j.stop, onclick: stopSearch}, j.stop ? T('Stopping…') : T('Stop'))),
      j.running && empty(T('Every improvement is saved to My teams at once. You can open other pages here, but keep this tab open.'))),
    h('section', {class: 'card'}, h('h2', {}, T('Attempts')), j.log.length ? h('table', {class: 'tries'}, h('tbody', {}, j.log.slice(-60).reverse().map(note))) : empty(T('No results yet.'))));
  if (was?.startsWith('se-')) ($(was) || $('se-again') || $('se-open') || $('se-stop'))?.focus();
}
/** The best DPS over time, in steps. */
function climb(p, end) {
  const W = 600, H = 120, lo = p[0][1], hi = p.at(-1)[1], X = t => t / end * W, Y = v => H - 6 - (v - lo) / (hi - lo || 1) * (H - 12), NS = 'http://www.w3.org/2000/svg';
  const s = document.createElementNS(NS, 'svg'), l = document.createElementNS(NS, 'path');
  for (const [k, v] of Object.entries({viewBox: `0 0 ${W} ${H}`, preserveAspectRatio: 'none', role: 'img', class: 'climb', 'aria-label': T('The best DPS rose from {0} to {1}', int(lo), int(hi))})) s.setAttribute(k, v);
  l.setAttribute('d', p.map(([t, v], i) => (i ? `H${X(t).toFixed(1)}V` : `M${X(t).toFixed(1)},`) + Y(v).toFixed(1)).join('') + `H${W}`);
  s.append(l);
  return h('div', {}, s, h('div', {class: 'row spread num small dim'}, h('span', {}, int(lo)), h('span', {}, int(hi))));
}

// ---------------------------------------------------------------------------------------------
// The work

const SLICE = [15, 60]; // seconds for one attempt; shorter when time is short, or one would use it all
let crew = null; // workers of the attempt in progress

/** Seconds the search has worked: its pauses do not count. */
const elapsed = () => job.running ? job.before + lineTime(job.turn) / 1000 : job.elapsed;
function stopSearch() {
  if (!job?.running) return;
  job.stop = true;
  openGate(job.turn);
  crew?.forEach(w => w.end());
  drawSearch();
}
/** One attempt by pronoia: `ready` are rotations to start from, none means from scratch. The answer is the best config. */
async function solve({src, carry, ready, lag, secs, seed}) {
  pool ||= makePool();
  const n = pool.n, turn = job.turn, begun = elapsed(), now = () => elapsed() - begun;
  const mine = crew = new Set();
  const make = async () => {
    const pauses = turn.pauses, w = await pool.make(clockStart(now()));
    w.pauses = pauses;
    if (job.stop) w.end(); else mine.add(w);
    await w.ask({task: {src, carry, ready, lag, walk: false}});
    return w;
  };
  let best = null, end = null, wake = [];
  try {
    const chief = await make();
    await chief.ask({lead: {secs, seed, threads: n}});
    const one = async () => {
      let w = await make();
      while (!end && !job.stop) {
        await workerGate(turn, w, now);
        if (end || job.stop) break;
        const o = await chief.ask({next: now()});
        if (o?.over) break;
        // nothing to do until another worker answers
        if (!o) { await new Promise(ok => { wake.push(ok); setTimeout(ok, 200); }); continue; }
        // a failed fight takes down only its own worker
        const got = await w.ask({work: o}).catch(async e => { if (job.stop) throw e; w.end(); mine.delete(w); w = await make(); return 'Nothing'; });
        const r = await chief.ask({done: {id: o.id, got, now: now()}});
        if (r.best) { best = r.best.file; job.trying = r.best.dps; }
        if (r.end) end = r.end;
        wake.splice(0).forEach(f => f());
      }
    };
    await Promise.all(Array.from({length: n}, one));
  } catch (e) {
    // stopped by the user: what is found so far still counts
    if (!job.stop) throw e;
  } finally {
    mine.forEach(w => w.end());
    if (crew === mine) crew = null;
    job.trying = null;
  }
  return end?.file || best;
}

/** Score a rotation; keep and save it if it is better than the best one. */
async function consider(m, what, order) {
  const note = {at: elapsed(), what, mean: null, better: false, error: null};
  job.log.push(note);
  const [r] = await call('/api/eval', {items: [played(m)], lag: order.lag, rolls: 300, detail: false});
  note.at = elapsed();
  if (r.error) { note.error = [r.error]; return; }
  note.mean = r.mean;
  if (job.best && r.skipped > 0) { note.error = ['some action cannot be played in some fights']; return; }
  if (job.best && r.mean <= job.best.mean * (1 + 1e-6)) return;
  note.better = true;
  // on the same rolls: a step within the error is kept to go on from, but is not called better
  const diff = x => x?.each && versus(r.each, x.each), step = diff(job.best);
  job.model = m;
  job.best = {mean: r.mean, se: r.se, lag: order.lag, each: r.each.map(round7), gain: diff(job.start)};
  note.small = !!step && (step[0] <= step[1] || !surelyBetter(job));
  job.points.push([note.at, r.mean]);
  // from now on there is a number to keep
  delete job.old;
  return true;
}
const ratingOf = ({mean, se, lag}) => ({mean, se, lag});
async function saveFound(order) {
  // nobody needs a team that is no better than the one they have
  if (!job.saved && !surelyBetter(job)) return;
  await keepNow();
  // whoever has written a rotation there meanwhile keeps it: the found one becomes a team of its own
  const into = job.saved || order.into, now = own.find(x => x.id === into), theirs = into && (!now || now.model.rounds.length > 0 && !(job.wrote && sameModel(played(now.model), job.wrote)));
  // the other rotations of that team stay in it
  const model = !theirs && now?.model.rotations ? {...job.model, rotations: now.model.rotations} : job.model;
  const {id} = await call('/api/save', {id: theirs ? null : into, name: order.name, model, rating: ratingOf(job.best)});
  job.saved = id;
  job.wrote = played(model);
  await loadOwn();
  keepJobs();
  // the open page of the team takes the found rotation
  if (at().path[0] === 'edit' && ed?.id === id || at().path[0] === 'own' && !$('dialog')?.open) route();
}
async function passes(order) {
  const text = async m => (await call('/api/text', m)).text, ready = () => lineGate(job.turn), over = () => job.stop || elapsed() >= order.minutes * 60;
  const step = (...what) => { job.step = what; drawSearch(); return what; };
  const attempt = async (what, src, from, seed) => {
    await ready();
    if (over()) return true;
    const secs = Math.round(Math.max(SLICE[0], Math.min(SLICE[1], order.minutes * 60 - elapsed())));
    const file = await solve({src, carry: order.carry, ready: from, lag: order.lag, secs, seed});
    if (!file) { if (!job.stop) job.log.push({at: elapsed(), what, mean: null, better: false, error: ['no rotation could be played']}); return false; }
    const m = await call('/api/parse', {text: file}), had = (job.model || order.model).characters;
    // the search itself plays against full HP, its answer is counted as the team is
    if (order.model.hp) m.hp = true;
    // a config holds only the real stats, not the standard ones kept beside them
    m.characters = m.characters.map(x => { const y = had.find(y => y.key === x.key); return y?.own ? y : x; });
    if (await consider(m, what, order)) await saveFound(order);
    return true;
  };
  let {scratch} = order, start = await text({...job.model || order.model, rounds: []});
  // one that goes on has all this already
  if (!job.best) {
    const before = job.old?.model;
    if (order.model.rounds.length && await consider(order.model, step('Current rotation'), order)) job.start = job.best;
    if (before?.rounds.length && await consider(before, step('The earlier search'), order)) { await saveFound(order); start = await text({...before, rounds: []}); }
  }
  for (let k = job.pass; !over(); k++) {
    job.pass = k;
    await ready();
    if (scratch) await attempt(step('Pass {0}: from scratch', k), start, [], 7 * k);
    if (over()) return;
    if (job.best) {
      const now = await text(job.model);
      // an unplayable rotation is no starting point
      if (!await attempt(step('Pass {0}: improving the best one', k), now, [now], 7 * k)) scratch = true;
    } else {
      scratch = true;
      if (k >= job.firstPass + 2) return 'No rotation could be played in three attempts: check the team and the gear';
    }
    await ready();
    if (over()) return;
    if (order.gear && job.best) {
      const what = step('Pass {0}: artifacts', k);
      if (await consider(await engineAsk({refit: {model: job.model, lag: order.lag}}), what, order)) await saveFound(order);
      // the next rotation is built for the new gear
      start = await text({...job.model, rounds: []});
    }
  }
}
/** A team is searched for once in the list: the same one again takes the place of its earlier search. */
function startSearch(order) {
  const key = hash(flat(played(order.model)) + order.lag), was = jobs.find(j => j.key === key);
  if (was && (was.running || was.turn?.state === 'waiting')) return was;
  const j = was || {id: Date.now().toString(36), key, state: null, elapsed: 0, start: null, best: null, model: null, points: [], log: [], saved: null, end: [], pass: 1, running: false, stop: false, trying: null, step: ['Starting']};
  if (!was) jobs.unshift(j);
  // what is asked now takes effect when the turn comes: until then the earlier answer stands
  queueSearch(j, false, order);
  return j;
}
/** Take a place in the line: `on` to go on with what is left, or else to do `order`. */
async function queueSearch(j, on, order = j.order) {
  if (j.running || j.turn?.state === 'waiting') return;
  const fresh = !j.order, total = order.minutes * 60, before = on ? j.elapsed : 0, spent = () => before + lineTime(j.turn) / 1000;
  if (fresh) Object.assign(j, {order, name: order.name, characters: order.model.characters.map(x => x.key), dry: order.model.dry, lag: order.lag, minutes: order.minutes, by: engineMark()});
  j.time = Date.now();
  j.turn = {run: true, name: () => T('Better rotation'), about: () => jobName({order}), href: jobLink(j), here: () => !!$('search') && jobShown() === j, part: () => spent() / total, left: () => Math.max(0, total - spent())};
  const turn = enterLine(j.turn);
  keepJobs();
  drawSearch();
  drawRuns();
  if (!await turn) { j.turn = null; return fresh ? dropSearch(j) : (keepJobs(), drawSearch(), drawRuns()); }
  if (!on) {
    const {start, best, model, points, log, elapsed, state, end} = j;
    Object.assign(j, {order, name: order.name, minutes: order.minutes, by: engineMark(), old: best ? {start, best, model, points, log, elapsed, state, end} : undefined, start: null, best: null, model: null, points: [], log: [], pass: 1});
  }
  j.before = before;
  j.firstPass = j.pass;
  await runSearch(j, order);
}
/** A waiting one was cancelled before it ever ran. */
function dropSearch(j) {
  const seen = $('search') && jobShown() === j;
  jobs = jobs.filter(x => x !== j);
  keepJobs();
  drawRuns();
  if (seen) { history.replaceState(null, '', '#search'); route().then(() => focusOn($('main').querySelector('h1'))); }
}
async function runSearch(j, order) {
  job = j;
  Object.assign(j, {running: true, stop: false, elapsed: j.before});
  const tick = setInterval(() => { j.elapsed = elapsed(); if (performance.now() - jobsKept > 5000) keepJobs(); drawSearch(); }, 1000);
  let failed = false;
  drawSearch();
  drawRuns();
  try {
    j.end = [await passes(order) || (!j.stop ? 'Time is up' : j.best ? 'Stopped' : 'Stopped before the first rotation was found')];
  } catch (e) {
    failed = !j.stop;
    j.end = failed ? ['The search stopped: {0}', e.message] : ['Stopped'];
  }
  clearInterval(tick);
  j.elapsed = elapsed();
  j.running = false;
  j.state = failed ? 'failed' : j.stop ? 'stopped' : 'done';
  // nothing new to show: the earlier answer is still there
  if (!j.best && j.old) Object.assign(j, j.old);
  delete j.old;
  leaveLine(j.turn, {failed, quiet: j.stop});
  j.turn = null;
  keepJobs();
  drawFrame();
  drawSearch();
  drawRuns();
}
/** The found team was deleted: put it into My teams once more. */
async function keepFound(j) {
  const {id} = await call('/api/save', {id: null, name: j.order.name, model: j.model, rating: ratingOf(j.best)});
  j.saved = id;
  j.wrote = played(j.model);
  await loadOwn();
  keepJobs();
  drawFrame();
  drawSearch();
  $('se-open')?.focus();
}

/** Unsaved changes left by the previous page (/old) become drafts of the new editor. */
function oldDrafts() {
  for (const k of Object.keys(localStorage).filter(k => k.startsWith('draft:mine:'))) try {
    const id = k.slice(6), x = own.find(y => y.id === id);
    if (x && !draftOf(id)) localStorage.setItem(draftKey(id), JSON.stringify({model: unpack(modern(JSON.parse(localStorage.getItem(k))))}));
    localStorage.removeItem(k);
  } catch { /* unreadable: leave it */ }
}
