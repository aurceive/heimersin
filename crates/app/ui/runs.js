'use strict';
// The page #search: the two searches that make something new and the list of their runs (docs/pages.md, "Long calculations").
// A run is kept by its own search, the strongest team in strongest.js and a better rotation in search.js; here both look the same.
// Loaded before base.js and uses its pieces when called.

const RUNS = 20;
/** One line of the list. `status`: running, paused, waiting, done, stopped, closed or failed; `was` is the stored run itself. */
function huntRun(j) {
  const on = hunt?.running && hunt.id === j.id, wait = !on && huntWaits(j), x = {who: j.who, main: j.main, level: j.level}, best = bestFirst(j)[0], s = j.steps?.at(-1), goes = !on && !wait && huntGoesOn(j);
  return {id: 'h' + j.id, was: j, time: j.time, keys: j.who, name: nameHunt(x) + (x.level > 1 ? ', ' + T('from level {0}', x.level) : ''), what: T('Strongest team'), href: huntLink(x), turn: on ? hunt.turn : wait || null,
    status: on ? hunt.stop ? 'stopping' : hunt.turn.state : wait ? 'waiting' : j.end === 'done' ? 'done' : j.end === 'stopped' || j.end === 'closed' ? j.end : 'failed',
    text: on ? [T(STEPS[j.steps.length - 1] || STEPS[0]), s && T('{0} of {1}', int(s.done), int(s.all))].filter(Boolean).join(', ') : j.end === 'done' ? T('Done') : endOf(j),
    dps: best?.mean, old: best && !sameEngine(j) ? T('Counted by an earlier version of the simulator') : best && changedRun(j) ? T('Your inventory has changed since') : '',
    stop: stopHunt, again: j.end !== 'done' && [goes ? T('Continue') : T('Search again'), guard(() => startHunt(x, goes))]};
}
function jobRun(j) {
  const on = j.running, wait = j.turn?.state === 'waiting', goes = jobGoesOn(j), gain = gainOf(j);
  return {id: 'r' + j.id, was: j, time: j.time, keys: j.characters, name: jobName(j), what: T('Better rotation'), href: jobLink(j), turn: on || wait ? j.turn : null,
    status: on ? j.stop ? 'stopping' : j.turn.state : wait ? 'waiting' : j.state || 'closed',
    text: on ? tell(j.step) : j.state === 'done' ? T('Done') : [endOfJob(j), j.elapsed > 0 && T('{0} of {1}', clock(j.elapsed), clock(j.minutes * 60))].filter(Boolean).join(' · '),
    dps: j.best?.mean, gain, sure: j.best && surelyBetter(j), old: !on && j.best && whyOldJob(j), note: !on && foundLost(j) && T('The team was deleted'),
    stop: stopSearch, again: j.state !== 'done' && [goes ? T('Continue') : T('Search again'), guard(() => goes ? queueSearch(j, true) : searchAgain(j))]};
}
const LIVE = ['running', 'paused', 'stopping'];
/** All of them: what runs, what waits in the order of the line, then the newest. */
function allRuns() {
  const list = [...stored().map(j => huntRun(hunt?.id === j.id ? hunt : j)), ...jobs.map(jobRun)], at = r => LIVE.includes(r.status) ? -1 : r.status === 'waiting' ? line.waiting.indexOf(r.turn) : Infinity;
  return list.sort((a, b) => (at(a) === at(b) ? 0 : at(a) - at(b)) || b.time - a.time);
}
/** The oldest ended ones make room. The teams they have saved stay in My teams. */
function trimRuns() {
  const live = j => j.running || j.turn?.state === 'waiting' || j.end === 'waiting' || hunt?.running && hunt.id === j.id, all = [...stored(), ...jobs], over = new Set(all.filter(j => !live(j)).sort((a, b) => b.time - a.time).slice(Math.max(0, RUNS - all.filter(live).length)));
  if (!over.size) return;
  hunts = stored().filter(j => !over.has(j));
  jobs = jobs.filter(j => !over.has(j));
  keepHunts();
  keepJobs(false);
}
const changedMarks = new WeakMap(); // by run: [the inventory, the own teams, the answer]; the list asks every second
function changedRun(j, ask = changedSince) {
  const v = changedMarks.get(j);
  if (v?.[0] === mine && v[1] === own) return v[2];
  const x = ask(j), on = Array.isArray(x) ? x.length > 0 : x;
  changedMarks.set(j, [mine, own, on]);
  return on;
}
function dropRun(r) {
  const list = allRuns(), n = list.findIndex(x => x.id === r.id), mineHunt = r.id[0] === 'h', was = mineHunt ? stored().find(j => j.id === r.was.id) : r.was;
  if (mineHunt) { hunts = stored().filter(j => j.id !== was.id); if (hunt?.id === was.id) hunt = null; keepHunts(); } else { jobs = jobs.filter(j => j !== was); if (job === was) job = null; keepJobs(); }
  drawRuns();
  const next = allRuns()[n] || allRuns()[n - 1];
  focusOn(next ? $('run-' + next.id) : $('runs')?.querySelector('h2'));
  say(T('Deleted: {0}', r.name), T('Undo'), () => {
    // the same question may have been asked again meanwhile: both stay
    if (mineHunt) { hunts = [...stored().filter(j => j.id !== was.id), was].sort((a, b) => b.time - a.time); keepHunts(); }
    else if (!jobs.includes(was)) { jobs = [...jobs, was].sort((a, b) => b.time - a.time); keepJobs(); }
    drawRuns();
    $('run-' + r.id)?.focus();
  });
}

// ---------------------------------------------------------------------------------------------
// The page

/** The way back from the page of a run. */
const runHead = title => h('div', {class: 'page-head run-head'}, h('a', {class: 'btn tool', href: '#search', 'aria-label': T('Back to Search'), title: T('Back to Search')}, icon('back')), h('h1', {}, title));
/** The two questions. The first that works without anything imported is the main one. */
function askCards() {
  const mineHas = hasMine() && mine.characters.length > 0;
  return h('div', {class: 'two asks'},
    h('section', {class: 'card'}, h('h2', {}, icon('team'), T('Strongest team')), h('p', {class: 'dim'}, mineHas ? T('The best teams of your characters around the ones you choose, each with its rotation.') : T('Chosen out of the characters you own: import them first.')),
      h('div', {class: 'row'}, mineHas ? act('plus', T('Choose characters'), () => addToHunt({who: [], main: null, level: FROM_LEVEL[0]}), 'main') : act('upload', T('Import'), importMine))),
    h('section', {class: 'card'}, h('h2', {}, icon('sort'), T('Better rotation')), h('p', {class: 'dim'}, T('A rotation with more damage for a team that you have or for one of the Base.')),
      h('div', {class: 'row'}, act('team', T('Choose a team'), teamToSearch, mineHas ? '' : 'main'))));
}
function pageSearch() {
  const [, tab, id] = at().path;
  if (tab === 'team') return pageStrongest();
  if (tab === 'rotation' && id) return pageRotation(id);
  setTimeout(() => { drawRuns(); drawLine(); }, 0);
  return [h('div', {class: 'page-head'}, h('h1', {}, T('Search'))), askCards(), h('section', {class: 'stack', id: 'runs'}), lineCard()];
}
/** A team for the search for a rotation: the own ones, then those of the Base. */
function teamToSearch() {
  const box = h('div', {class: 'stack'}), fits = (keys, name, q) => !q || (name + ' ' + keys.flatMap(k => [character(k).ru, character(k).en]).join(' ')).toLowerCase().includes(q.trim().toLowerCase());
  const row = (keys, name, note, dps, on) => h('button', {type: 'button', class: 'team-line pick-team', onclick: guard(on)}, h('span', {class: 'faces'}, keys.map(k => face(k, 'round'))), h('span', {class: 'cut'}, h('b', {}, name), note && h('span', {class: 'dim small'}, note)), h('b', {class: 'num'}, dps ? int(dps) : '—'));
  const draw = q => {
    const mineList = own.filter(x => x.characters.length && fits(x.characters, x.name, q)), base = [...baseTeams].filter(s => fits(s.characters, '', q)).sort((a, b) => peak(b).mean - peak(a).mean);
    box.replaceChildren(...[
      mineList.length > 0 && [h('h3', {}, T('My teams')), h('div', {class: 'team-lines'}, mineList.map(x => row(x.characters, x.name, teamNames(x.characters), x.rating?.mean, () => searchOwn(x))))],
      base.length > 0 && [h('h3', {}, T('Base')), h('div', {class: 'team-lines'}, base.map(s => row(s.characters, teamNames(s.characters), '', peak(s).mean, async () => searchBase(s, await baseTeam(s.id)))))],
      !mineList.length && !base.length && empty(T('Nothing found.'))].flat().filter(Boolean));
  };
  draw('');
  dialog(dialogHead(T('Choose a team')), h('div', {class: 'list-bar'}, searchField(T('Search teams'), '', draw)), box);
  $('dialog').classList.add('wide-dialog');
}

/** Rows are made anew only when something in them other than the time and the count has changed: a press must not miss. */
function drawRuns() {
  const box = $('runs');
  if (!box) return;
  const list = allRuns(), was = document.activeElement?.id;
  if (!list.length) {
    if (box.dataset.empty !== lang) box.replaceChildren(h('h2', {}, T('Runs')), empty(T('Nothing has been searched for yet. A search takes minutes; what it finds stays here.')));
    box.dataset.empty = lang;
    return;
  }
  delete box.dataset.empty;
  let rows = box.querySelector('.run-rows');
  if (!rows) box.replaceChildren(h('h2', {}, T('Runs')), rows = h('div', {class: 'run-rows'}));
  const old = new Map([...rows.children].map(x => [x.run, x]));
  const next = list.map(r => {
    const sig = JSON.stringify([lang, r.name, r.status, r.dps, r.old, r.note, r.again?.[0], r.time, r.turn ? '' : r.text]), el = old.get(r.id);
    const row = el?.sig === sig ? el : Object.assign(runRow(r), {run: r.id, sig});
    row.live(r);
    return row;
  });
  if (next.length !== rows.children.length || next.some((x, i) => rows.children[i] !== x)) {
    rows.replaceChildren(...next);
    if (was && document.activeElement?.id !== was) focusOn($(was) || (was.startsWith('run-') ? $(was.replace(/-(act|no)$/, '')) : null));
  }
}
function runRow(r) {
  const live = LIVE.includes(r.status), text = h('span', {}), time = h('span', {class: 'dim num'}), bar = h('i', {}), id = 'run-' + r.id, when = new Date(r.time).toLocaleDateString(lang === 'ru' ? 'ru-RU' : 'en-US', {day: 'numeric', month: 'short'});
  const button = r.status === 'waiting' ? h('button', {id: id + '-act', type: 'button', onclick: () => cancelTurn(r.turn)}, T('Do not start'))
    : live ? h('button', {id: id + '-act', type: 'button', disabled: r.status === 'stopping', onclick: () => { r.stop(); drawRuns(); }}, r.status === 'stopping' ? T('Stopping…') : T('Stop'))
    : r.again && h('button', {id: id + '-act', type: 'button', onclick: r.again[1]}, r.again[0]);
  const row = h('article', {class: 'run-row' + (r.old ? ' old' : '')},
    h('a', {id, class: 'cover', href: r.href, 'aria-label': [r.what, r.name].join(': ')}),
    h('span', {class: 'faces'}, r.keys.map(k => face(k, 'round'))),
    h('span', {class: 'run-name'}, h('b', {class: 'cut', title: r.name}, r.name), h('span', {class: 'dim small'}, r.what, ' · ', when)),
    h('span', {class: 'run-state small'}, h('span', {class: 'row spread'}, text, time), live && h('span', {class: 'progress', 'aria-hidden': 'true'}, bar), (r.old || r.note) && h('span', {class: 'dim'}, [r.old, r.note].filter(Boolean).join(' '))),
    h('span', {class: 'run-dps'}, r.dps ? [h('b', {class: 'num'}, int(r.dps)), h('span', {class: 'dim small'}, ' DPS'), r.gain != null && h('span', {class: 'small num ' + (r.gain > 0 && r.sure ? 'good' : 'dim')}, r.gain <= 0 ? T('nothing better') : r.sure ? '+' + pct(r.gain) : T('within the error'))] : h('span', {class: 'dim'}, '—')),
    h('span', {class: 'row run-acts'}, button, !r.turn && tool('close', T('Delete: {0}', r.name), () => dropRun(r), {id: id + '-no'})));
  row.live = r => {
    text.textContent = r.status === 'waiting' ? placeInLine(r.turn) : r.status === 'paused' ? T('Paused for a short calculation') : r.text;
    const left = r.status === 'running' ? r.turn.left?.() ?? null : null;
    time.textContent = left === null ? '' : leftText(left);
    if (live) bar.style.width = Math.round((r.turn.part?.() || 0) * 100) + '%';
  };
  return row;
}
