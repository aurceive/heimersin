'use strict';
// The strongest team for chosen characters out of everything the user owns: the tab of #search that opens by itself. Every team is
// looked at, the best ones get a rotation, and the best of those a longer search (docs/search/teams.md). What it finds is kept
// in this browser. Loaded before base.js and uses its pieces when called.

/** How many teams get to the next step, and how long one rotation is searched for there, seconds of one thread. */
const HUNT = {close: 3000, first: 100, firstSecs: 4, more: 30, moreSecs: 12, last: 12, lastSecs: 60, kept: 40, stored: 5};
/** A look at one team, seconds of one thread: they are only for the guess before the first measurement. */
const LOOK = {rough: .008, close: .07, tail: 9};
const EQUAL = .05; // two searches for one team may differ by this much
const FROM_LEVEL = [80, 70, 60, 1];

let hunt = null; // the one on the page: running, or the last one
let hunts = null; // the stored ones, the last first
const stored = () => hunts ||= (() => { try { return (JSON.parse(localStorage.getItem('strongest')) || []).map(({running, ...j}) => running ? {...j, end: 'closed'} : j); } catch { return []; } })();
const huntNow = () => hunt ||= stored()[0] || null;
/** Without space the results live until the page is closed. A search that has found nothing yet does not replace what an earlier one has. */
function keepHunt(j) {
  j.kept = performance.now();
  const was = stored().find(y => y.id === j.id), {stop, crew, kept, pool, ready, turn, ...x} = j;
  if (!j.rows.length && was?.rows.length) { Object.assign(was, {running: false, end: was.end || j.end || 'stopped'}); putLocal('strongest', huntsText()); return; }
  hunts = [{...x, rows: bestFirst(j).slice(0, HUNT.kept).map(({view, ...r}) => r)}, ...stored().filter(y => y.id !== j.id)].slice(0, HUNT.stored);
  // the builds of those who are in no kept team are not needed
  const used = new Set(hunts[0].rows.flatMap(r => r.keys));
  hunts[0].builds = Object.fromEntries(Object.entries(j.builds).filter(([k]) => used.has(k)));
  putLocal('strongest', huntsText());
}
/** Without the drawings of the unfolded rows. */
const huntsText = () => JSON.stringify(hunts, (k, v) => k === 'view' ? undefined : v);
addEventListener('pagehide', () => { if (hunt?.running) keepHunt(hunt); });
/** Counted by the simulator of this page? */
const sameEngine = j => j.by === engineMark();
/** What was cut short after the teams had been looked at can go on with the rest. */
const huntGoesOn = j => !!j.plan && !j.running && j.end !== 'done' && sameEngine(j) && !changedSince(j).length;

// ---------------------------------------------------------------------------------------------
// The question. It is in the address: ?who=<characters>&main=<one of them>&level=<the lowest level of the others>

const wholeKey = k => meta.characters.find(x => teamKey(x.key) === k)?.key;
/** Why an owned character cannot take part, or nothing. The chosen ones may be of any level. */
function leftOut(k, level = 0) {
  if (!wholeKey(k)) return T('the simulator does not know them yet');
  if (!geared(k)) return T('no gear in the inventory');
  if (mineCharacter(k).level < level) return T('below level {0}', level);
}
function question() {
  const {q} = at(), j = huntNow(), who = (q.get('who') || '').split(',').map(teamKey).filter((k, i, v) => k && everyone[k] && v.indexOf(k) === i).slice(0, SLOTS - 1);
  if (!who.length) return j && !q.has('level') ? {who: j.who, main: j.main, level: j.level} : {who: [], main: null, level: +q.get('level') || FROM_LEVEL[0]};
  return {who, main: who.find(k => k === teamKey(q.get('main') || '')) || null, level: FROM_LEVEL.find(l => l === +q.get('level')) || FROM_LEVEL[0]};
}
const questionKey = x => [[...x.who].sort().join(), x.main, x.level].join('|');
const huntLink = x => '#search/team?' + new URLSearchParams({who: x.who.join(), ...x.main && {main: x.main}, level: x.level});
/** The search for this question: the one that runs, or what is kept of an earlier one. */
const huntFor = x => [hunt, ...stored()].find(y => y && questionKey(y) === questionKey(x)) || null;
const huntWaits = x => line.waiting.find(y => y.hunt && questionKey(y.hunt) === questionKey(x));
function ask1(x, focus) {
  history.replaceState(null, '', huntLink(x));
  drawAsk();
  drawProgress();
  drawFound(true);
  drawLine();
  if (focus) $(focus)?.focus();
}
/** Who can be with the chosen ones: {mates, out: [[key, reason]], teams}. */
function matesOf({who, level}) {
  const keys = mine.characters.map(x => teamKey(low(x.key))).filter((k, i, v) => everyone[k] && v.indexOf(k) === i && !who.includes(k)), out = keys.map(k => [k, leftOut(k, level)]).filter(x => x[1]);
  // there is only one Traveler
  const taken = who.some(k => wearer(k) === 'traveler'), mates = keys.filter(k => !out.some(x => x[0] === k) && !(taken && wearer(k) === 'traveler')), n = SLOTS - who.length;
  let teams = mates.length < n ? 0 : 1;
  for (let i = 0; i < n; i++) teams = teams * (mates.length - i) / (i + 1);
  return {mates, out, teams: Math.round(teams)};
}
const whyNot = (x, m) => !x.who.length ? T('Choose at least one character.') : x.who.map(k => [k, mineCharacter(k) ? leftOut(k) : T('not in the inventory')]).filter(y => y[1]).map(([k, why]) => `${character(k).name}: ${why}`)[0] || (!m.teams ? T('Too few characters for a team: lower the level.') : '');
/** All of it in seconds of this computer, before anything is measured. */
const guess = (teams, main) => (teams * LOOK.rough * (main ? 1 : SLOTS) + Math.min(teams, HUNT.close) * LOOK.close + later(teams)) / threads();
const threads = () => Math.max(1, Math.min(10, (navigator.hardwareConcurrency || 4) - 2));
const later = teams => Math.min(teams, HUNT.first) * (HUNT.firstSecs + 2) + Math.min(teams, HUNT.more) * (HUNT.moreSecs + 1) + Math.min(teams, HUNT.last) * (HUNT.lastSecs + LOOK.tail);
const inMinutes = s => Math.max(1, Math.ceil(s / 60));

// ---------------------------------------------------------------------------------------------
// The page

/** The two searches of #search. The address without a tab opens the one that runs, or else the last one. */
const searchTabs = now => h('nav', {class: 'tabs', 'aria-label': T('What to search for')}, [['team', 'team', T('Strongest team')], ['rotation', 'sort', T('Rotation')]].map(([k, ic, n]) => h('a', {href: '#search/' + k, 'aria-current': k === now && 'page'}, icon(ic), n)));
const searchTab = () => at().path[1] || (job && (job.running || !hunt?.running && job.last) ? 'rotation' : 'team');
let goTo = null; // where the focus goes after an entry of Earlier
function pageStrongest() {
  if (!meta) return [];
  setTimeout(() => { drawAsk(); drawProgress(); drawFound(true); if (goTo) ($(goTo) || $('st-list')?.querySelector('button'))?.focus(); goTo = null; drawLine(); }, 0);
  return [h('div', {class: 'page-head'}, h('h1', {}, T('Strongest team')), searchTabs('team')), ...hasMine() ? [h('div', {class: 'strong-top'}, h('section', {class: 'card', id: 'st-ask'}), h('section', {class: 'card', id: 'st-progress', hidden: true})), lineCard(), h('section', {class: 'stack', id: 'st-found'}), h('section', {class: 'stack', id: 'st-earlier'})]
    : [blank('team', T('Your characters are needed first'), T('The strongest team is chosen out of the characters you own, with the gear they wear. Load them from a scanner’s file or from your showcase.'), act('upload', T('Import'), importMine, 'main'))]];
}
function drawAsk() {
  const box = $('st-ask');
  if (!box) return;
  const x = question(), m = matesOf(x), why = whyNot(x, m), same = huntFor(x), run = !!same?.running, waits = huntWaits(x), on = !!same && huntGoesOn(same), wait = willWait(), was = document.activeElement?.id, open = $('st-out')?.open;
  const press = (id, on, go, ...text) => h('button', {id, type: 'button', class: 'press', 'aria-pressed': String(on), onclick: go}, ...text);
  const reasons = [...new Set(m.out.map(y => y[1]))].map(why => [why, m.out.filter(y => y[1] === why)]), left = m.out.length;
  box.replaceChildren(...[
    h('div', {class: 'strong-line'}, h('h2', {id: 'st-who'}, T('In the team')), h('div', {class: 'who-chips', role: 'group', 'aria-labelledby': 'st-who'}, x.who.map(k => h('button', {id: 'st-no-' + k, type: 'button', class: 'who-chip', 'aria-label': T('Remove {0}', character(k).name), onclick: () => ask1({...x, who: x.who.filter(y => y !== k), main: x.main === k ? null : x.main}, 'st-add')}, face(k, 'round'), character(k).name, icon('close'))),
      x.who.length < SLOTS - 1 && h('button', {id: 'st-add', type: 'button', class: x.who.length ? '' : 'main', onclick: () => addToHunt(x)}, icon('plus'), T('Add')))),
    x.who.length > 0 && h('div', {class: 'strong-line'}, h('h2', {id: 'st-main'}, T('Main')), h('div', {class: 'stack strong-main'}, h('div', {class: 'toggles', role: 'group', 'aria-labelledby': 'st-main'}, press('st-any', !x.main, () => ask1({...x, main: null}, 'st-any'), T('Nobody in particular')), x.who.map(k => press('st-main-' + k, x.main === k, () => ask1({...x, main: k}, 'st-main-' + k), face(k, 'round'), character(k).name))),
      h('p', {class: 'dim small'}, x.main ? T('On the field and deals more damage than any teammate.') : T('Anyone may be on the field and deal the most damage.')))),
    x.who.length > 0 && h('div', {class: 'strong-line'}, h('h2', {id: 'st-level'}, T('Level from')), h('div', {class: 'stack strong-main'}, h('div', {class: 'toggles', role: 'group', 'aria-labelledby': 'st-level'}, FROM_LEVEL.map(l => press('st-level-' + l, x.level === l, () => ask1({...x, level: l}, 'st-level-' + l), l > 1 ? l : T('any')))),
      h('p', {class: 'dim small num'}, T('To choose from: {0}, {1}.', many(m.mates.length, 'character', 'characters'), many(m.teams, 'team', 'teams'))),
      left > 0 && h('details', {id: 'st-out', open: !!open}, h('summary', {}, T('Left out: {0}', left)), h('div', {class: 'stack'}, reasons.map(([why, v]) => h('p', {class: 'small'}, h('b', {}, why[0].toUpperCase() + why.slice(1) + ': '), h('span', {class: 'dim'}, v.map(y => character(y[0]).name).join(', ')))))))),
    waits && h('div', {class: 'row'}, inPlace(waits), h('button', {id: 'st-cancel', type: 'button', onclick: () => cancelTurn(waits)}, T('Do not start')), h('span', {class: 'dim small'}, T('It starts by itself. You can open other pages here, but keep this tab open.'))),
    !run && !waits && h('div', {class: 'row'}, h('button', {id: 'st-go', type: 'button', class: x.who.length ? 'main' : '', disabled: !!why, onclick: guard(() => startHunt(x, on))}, icon('search'), on ? T('Continue') : same?.rows.length ? T('Search again') : T('Find the strongest')),
      on && h('button', {id: 'st-again', type: 'button', disabled: !!why, onclick: guard(() => startHunt(x))}, T('Search again')),
      h('span', {class: 'dim small'}, why || wait || !on && [T('About {0} min on this computer.', inMinutes(guess(m.teams, x.main))), ' ', same && sameEngine(same) && same.rows.length ? T('The best rotation of the two searches stays.') : '']))].filter(Boolean));
  if (was?.startsWith('st-')) $(was)?.focus();
}
const addToHunt = x => characterGrid(T('Who has to be in the team'), {list: mine.characters.map(c => teamKey(low(c.key))).filter((k, i, v) => everyone[k] && v.indexOf(k) === i).map(character), mineFirst: true,
  off: k => x.who.includes(k) ? T('already on the team') : x.who.some(y => wearer(y) === 'traveler') && wearer(k) === 'traveler' ? T('already on the team') : leftOut(k) || '', on: k => { shut(); ask1({...x, who: [...x.who, k]}, 'st-main-' + k); }});

const STEPS = ['Going over the teams', 'Looking closer at the best', 'Searching for rotations', 'Improving the best'];
function drawProgress() {
  const box = $('st-progress'), j = huntFor(question());
  if (!box) return;
  box.hidden = !j?.running;
  if (box.hidden) return;
  const was = document.activeElement?.id, left = timeLeft(j);
  box.replaceChildren(...[h('div', {class: 'row spread'}, h('h2', {}, nameHunt(j)), h('span', {class: 'num dim'}, j.turn.state === 'paused' && !j.stop ? T('Paused for a short calculation') : [clock(lineTime(j.turn) / 1000), left != null && !j.stop && ' · ' + leftText(left)])),
    h('ol', {class: 'strong-steps'}, STEPS.map((name, i) => { const s = j.steps[i], now = i === j.steps.length - 1; return h('li', {class: now ? '' : s ? 'done' : 'dim', 'aria-current': now && 'step'}, s && !now ? icon('check') : h('span', {class: 'num'}, i + 1), h('span', {}, T(name)), s && h('span', {class: 'num dim'}, now ? T('{0} of {1}', int(s.done), int(s.all)) : int(s.done)), now && h('div', {class: 'progress', role: 'progressbar', 'aria-label': T(name), 'aria-valuemin': 0, 'aria-valuemax': s.all, 'aria-valuenow': s.done}, h('i', {style: `width:${s.all ? s.done / s.all * 100 : 0}%`}))); })),
    j.steps.length < 3 && empty(T('The first teams with DPS appear after the first two steps.')),
    h('div', {class: 'row'}, h('button', {id: 'st-stop', type: 'button', disabled: j.stop, onclick: stopHunt}, j.stop ? T('Stopping…') : T('Stop')), h('span', {class: 'dim small'}, T('You can open other pages here, but keep this tab open.')))].filter(Boolean));
  if (was === 'st-stop') $(was)?.focus();
}
const nameHunt = j => teamNames(j.who) + (j.main && j.who.length > 1 ? ` (${T('main: {0}', character(j.main).name)})` : '');
/** Seconds to go, once this step has a speed. The rotation steps take as long as they are told to: they are counted by what is left. */
function timeLeft(j) {
  const s = j.steps.at(-1), n = j.steps.length, spent = (lineTime(j.turn) - s?.begun) / 1000;
  if (n > 2) {
    const all = j.steps[2].all, last = Math.min(all, HUNT.last), more = Math.min(all, HUNT.more), left = n > 3 ? s.all - s.done : last + more, ending = Math.min(left, last);
    return ((n > 3 ? 0 : (s.all - s.done) * (HUNT.firstSecs + 2)) + (left - ending) * (HUNT.moreSecs + 1) + ending * (HUNT.lastSecs + LOOK.tail)) / threads();
  }
  if (!s || s.done < s.all * .03 || spent < 2) return null;
  const now = spent / s.done * (s.all - s.done);
  // a close look is this much longer than a rough one
  return now + (n < 2 ? spent / s.done * LOOK.close / LOOK.rough / (j.main ? 1 : SLOTS) * Math.min(s.all, HUNT.close) : 0) + later(j.steps[0].all) / threads();
}

// --- The answer

const bestFirst = j => [...j.rows].sort((a, b) => b.mean - a.mean);
const rowModel = (j, r) => ({characters: r.keys.map(k => clone(j.builds[k])), rounds: r.rounds, dry: false});
let shown = [], openRow = null, allFound = false; // the teams on the screen in their order there, the unfolded one
const ROWS = 12;
/** A row under the pointer or with the focus stays where it is; the new order waits for a press. */
const held = box => !!openRow || box.matches(':focus-within') || matchMedia('(hover:hover)').matches && !!box.querySelector('.strong-row:hover');
function drawFound(anew) {
  const box = $('st-found'), x = question(), j = huntFor(x);
  if (!box) return;
  drawEarlier(j);
  if (!j || j.running && !j.rows.length) { shown = []; openRow = null; return box.replaceChildren(); }
  const list = bestFirst(j), order = list.map(r => r.id);
  if (anew && !order.includes(openRow)) openRow = null;
  const list0 = $('st-list'), moved = order.join() !== shown.join(), wait = !anew && list0 && moved && held(list0), was = document.activeElement?.id;
  if (!wait) shown = order;
  const rows = shown.map(id => list.find(r => r.id === id)).filter(Boolean), top = list[0]?.mean, some = allFound ? rows : rows.slice(0, ROWS), split = some.findIndex(r => r.mean < top * (1 - EQUAL));
  const line = (r, i) => rowOf(j, r, i, list[0]), changed = changedSince(j), odd = notQuite(j, some), older = !sameEngine(j), oddOpen = $('st-odd')?.open;
  box.replaceChildren(...[
    h('div', {class: 'row spread'}, h('h2', {}, nameHunt(j), rows.length > 0 && h('span', {class: 'dim num'}, ' ' + many(rows.length, 'team', 'teams'))), !j.running && !huntWaits(x) && rows.length > 0 && h('span', {class: 'dim small'}, endOf(j))),
    older && h('div', {class: 'note'}, h('span', {}, T('Counted by an earlier version of the simulator'))),
    changed.length > 0 && h('div', {class: 'note'}, h('span', {}, T('Your inventory has changed since: {0}. These numbers are for the earlier gear.', teamNames(changed)))),
    wait && h('div', {class: 'note', role: 'status'}, h('span', {}, T('The order has changed')), h('button', {id: 'st-order', type: 'button', onclick: () => { openRow = null; drawFound(true); $('st-list')?.querySelector('button')?.focus(); }}, T('Update'))),
    !rows.length && nobody(j, x),
    rows.length > 0 && h('div', {class: 'strong-list' + (older ? ' old' : ''), id: 'st-list'}, split !== 0 && h('h3', {}, T('About equal to the best')), some.slice(0, split < 0 ? some.length : split).map(line), split > 0 && [h('h3', {}, T('Weaker')), some.slice(split).map((r, i) => line(r, i + split))]),
    rows.length > ROWS && h('button', {id: 'st-all', type: 'button', class: 'quiet', onclick: () => { allFound = !allFound; drawFound(); }}, allFound ? T('Only the best') : T('Show all: {0}', rows.length)),
    odd.length > 0 && h('details', {id: 'st-odd', open: !!oddOpen}, h('summary', {}, T('Counted not quite as in the inventory: {0}', odd.map(y => y[0]).join(', '))), h('div', {class: 'stack'}, quiteText(odd))),
    rows.length > 0 && h('p', {class: 'dim small'}, T('The best found, not proven to be the best. A repeated search can change the numbers by up to 5%.'), ' ', T('With the gear the characters wear now; it can be picked on the team’s page.'), j.aside > 0 && ' ' + T('Not shown, because a teammate dealt more damage there: {0}.', j.aside), j.failed > 0 && ' ' + T('Could not play: {0}.', j.failed))].filter(Boolean));
  if (was?.startsWith('st-')) $(was)?.focus({preventScroll: true});
}
const endOf = j => j.end === 'done' ? T('Teams looked at: {0}', int(j.steps[0]?.all || 0)) : j.end === 'closed' ? [T('Interrupted: the page was closed'), j.steps.length > 2 && T('{0} of {1} tried', j.steps[2].done, j.steps[2].all)].filter(Boolean).join(' · ') : j.end === 'stopped' ? j.steps.length > 2 ? T('Stopped: a rotation was searched for in {0} of {1} teams', j.steps[2].done, j.steps[2].all) : T('Stopped before the first rotation was found') : T('The search stopped: {0}', j.end);
function nobody(j, x) {
  return j.end !== 'done' ? h('div', {class: 'none'}, h('h2', {}, T('No teams yet')), empty(endOf(j) + '.')) : h('div', {class: 'none'}, h('h2', {}, T('Nothing found')), empty(j.main ? T('No team could be played with {0} as the main one.', character(j.main).name) : T('None of these teams could be played.')),
    j.main && h('button', {id: 'st-nomain', type: 'button', onclick: guard(() => { const y = {...x, main: null}; history.replaceState(null, '', huntLink(y)); return startHunt(y); })}, T('Search without a main one')));
}
/** Whose gear or levels are not those of the search any more. */
function changedSince(j) {
  return Object.values(j.builds).filter(x => j.rows.some(r => r.keys.includes(x.key))).filter(x => {
    if (!geared(x.key)) return true;
    const y = clone(x);
    wearMine(y);
    y.cons = Math.min(y.cons, j.limits[x.key] ?? 6);
    return buildSum(x) !== buildSum(y);
  }).map(x => x.key);
}
/** What is counted not quite as in the inventory: [[name, why]] of these teams. */
function notQuite(j, rows) {
  return [...new Set(rows.flatMap(r => r.keys))].filter(geared).map(k => {
    const x = j.builds[k], c = mineCharacter(k).constellation, y = {...x, cons: c}, more = gapsOf(y, wearMine(clone(x)), wornBy('weapons', k).length, wornBy('artifacts', k).length);
    return [character(k).name, [j.limits[k] < c && T('the simulator does not support C{0} yet, counted with C{1}', c, x.cons), ...more].filter(Boolean).join('; ')];
  }).filter(y => y[1]);
}
const quiteText = v => v.map(([name, why]) => h('p', {class: 'small'}, h('b', {}, name + ': '), h('span', {class: 'dim'}, why)));
function rowOf(j, r, i, first) {
  const open = openRow === r.id, names = teamNames(r.keys), gap = r.mean / first.mean - 1, team = own.find(y => y.id === r.saved);
  const order = [...r.keys].sort((a, b) => r.shares[b] - r.shares[a]);
  return h('article', {class: 'strong-row' + (open ? ' open' : '')},
    h('button', {id: 'st-row-' + r.id, type: 'button', class: 'strong-head', 'aria-expanded': String(open), 'aria-label': `${i + 1}. ${names}, ${int(r.mean)} DPS`, onclick: () => { openRow = open ? null : r.id; drawFound(); }},
      h('span', {class: 'num dim'}, i + 1), h('span', {class: 'strong-four'}, order.map(k => h('span', {class: 'strong-mem', style: tint(k)}, face(k, 'round'), h('span', {}, h('b', {class: 'cut', title: character(k).name}, character(k).name), h('span', {class: 'dim small num'}, pct(r.shares[k]), teamKey(k) === j.main && ' · ' + T('main')))))),
      h('span', {class: 'strong-dps'}, h('b', {class: 'num'}, int(r.mean)), h('span', {class: 'dim small num'}, `± ${int(r.se)} DPS`)), h('span', {class: 'dim small num strong-gap'}, r === first ? '' : T('{0} from the first', pct(gap))), icon('down', open ? 'turned' : '')),
    team ? h('a', {id: 'st-open-' + r.id, class: 'btn', href: deskLink(team.id)}, T('Open')) : h('button', {id: 'st-save-' + r.id, type: 'button', 'aria-label': T('Save') + ': ' + names, onclick: guard(() => saveRow(j, r))}, T('Save')),
    open && h('div', {class: 'strong-more stack'}, quiteText(notQuite(j, [r])), r.view?.rounds === r.rounds ? r.view.box : (r.view = {rounds: r.rounds, box: insideOf(rowModel(j, r), order)}).box));
}
/** The rotation and the gear of a found team, the way its own page shows them. */
function insideOf(m, order) {
  const wait = h('div', {class: 'wait'}, T('Calculating the fight…')), x = played(m);
  fight(x).then(d => wait.replaceWith(timeline(x, d, null, null, null, true))).catch(e => wait.replaceWith(empty(T('The fight was not calculated: {0}', e.message))));
  return h('div', {class: 'stack'}, h('div', {class: 'strong-gear'}, four(order.map(k => m.characters.find(x => x.key === k)))), wait, h('dl', {class: 'code'}, sameRounds(x.rounds).map(g => [h('dt', {}, g.from === g.to ? g.from + 1 : `${g.from + 1}–${g.to + 1}`), h('dd', {}, roundCode(x.rounds[g.from]))])));
}
function drawEarlier(j) {
  const box = $('st-earlier'), list = stored().filter(y => y.id !== j?.id && !(hunt?.running && y.id === hunt.id));
  if (!box) return;
  box.hidden = !list.length || !!j?.running;
  const when = t => new Date(t).toLocaleDateString(lang === 'ru' ? 'ru-RU' : 'en-US', {day: 'numeric', month: 'short'});
  box.replaceChildren(h('h2', {}, T('Earlier')), h('div', {class: 'team-lines'}, list.map(y => h('a', {class: 'team-line', href: huntLink(y), onclick: () => { goTo = y.rows.length ? 'st-row-' + bestFirst(y)[0].id : 'st-go'; }}, h('span', {class: 'faces'}, y.who.map(k => face(k, 'round'))), h('span', {class: 'cut'}, nameHunt(y)), h('span', {class: 'dim small strong-when'}, y.level > 1 && T('from level {0}', y.level) + ' · ', when(y.time)), h('b', {class: 'num'}, y.rows.length ? int(bestFirst(y)[0].mean) : '—')))));
}

/** The team goes to My teams following the inventory, as if it had been made there. */
const teamToKeep = (j, r) => { const m = rowModel(j, r); for (const x of m.characters) if (!fits(x)) x.linked = false; return pack(m); };
async function saveRow(j, r, id = null) {
  const model = teamToKeep(j, r), was = own.find(y => y.id === id);
  ({id: r.saved} = await call('/api/save', {id, name: was?.name ?? T('{0}, strongest', character(j.main || j.who[0]).name) + ': ' + teamNames(r.keys.filter(k => teamKey(k) !== (j.main || j.who[0]))), model, rating: {mean: r.mean, se: r.se, lag: [0, 10]}}));
  r.wrote = r.rounds;
  await loadOwn();
  keepHunt(j);
  if (id) return;
  drawFrame();
  drawFound();
  $('st-open-' + r.id)?.focus();
  say(T('The team is now in My teams.'), T('Open'), () => go(deskLink(r.saved)));
}
/** A better rotation goes into the saved team too, unless the user has changed it. */
async function renewSaved(j, r) {
  const x = own.find(y => y.id === r.saved);
  if (!x || ed?.id === x.id && ed.unsaved || !sameModel(played(x.model), played({...rowModel(j, r), rounds: r.wrote}))) return;
  await saveRow(j, r, x.id);
  if (at().path[0] === 'edit' && ed?.id === x.id) route();
}

// ---------------------------------------------------------------------------------------------
// The work

function stopHunt() {
  const j = hunt;
  if (!j?.running) return;
  j.stop = true;
  openGate(j.turn);
  j.crew.forEach(w => w.end());
  drawProgress();
}
/** Do the jobs on all threads until they end or the search is stopped. */
async function onThreads(j, jobs, f) {
  pool ||= makePool();
  let i = 0;
  await Promise.all(Array.from({length: Math.min(pool.n, jobs.length)}, async () => {
    for (;;) {
      await lineGate(j.turn);
      if (i >= jobs.length || j.stop) return;
      await f(jobs[i++]);
    }
  }));
}
const step1 = (j, all) => { const s = {done: 0, all, begun: lineTime(j.turn)}; j.steps.push(s); drawProgress(); return s; };

/** The builds the characters wear, with the constellations the simulator plays. */
async function buildsFor(j, keys) {
  await onThreads(j, keys, async k => {
    const x = await gearFor(k);
    wearMine(x);
    delete x.off;
    // a constellation it lacks is named by the first fight
    for (let again = true; again;) {
      const [r] = await engineAsk({eval: {items: [{characters: [x], rounds: Array(6).fill(k + ' attack'), dry: false}], lag: [0, 10], rolls: 1, detail: false}}, 60), c = r.error && limitOf(r.error);
      again = !!c && c[0] === k && c[1] < x.cons;
      if (again) { x.cons = j.limits[k] = c[1]; learnLimit(teamKey(k), c[1]); }
    }
    // the constellation may be known from an earlier search
    if (x.cons < mineCharacter(k).constellation) j.limits[k] = x.cons;
    j.builds[k] = x;
  });
}
/** What the module thinks of the teams. One that breaks it is found by halves and left out. */
async function lookAt(j, teams, tops) {
  try {
    return await engineAsk({scout: {pool: j.pool, teams, main: j.main ? 0 : null, tops}}, 300);
  } catch (e) {
    if (++j.broken > 60) throw e;
    if (j.stop || teams.length < 2) return teams.map(() => null);
    const n = teams.length >> 1;
    return [...await lookAt(j, teams.slice(0, n), tops), ...await lookAt(j, teams.slice(n), tops)];
  }
}
/** Every team with the chosen ones, as places in the pool; the main one stands first. */
function* allTeams(keys, fixed) {
  const traveler = keys.map(k => wearer(teamKey(k)) === 'traveler');
  const more = function* (team, from) {
    if (team.length === SLOTS) { yield team; return; }
    for (let i = from; i < keys.length; i++) if (!traveler[i] || !team.some(t => traveler[t])) yield* more([...team, i], i + 1);
  };
  yield* more(keys.slice(0, fixed).map((_, i) => i), fixed);
}
async function lookStep(j, teams, tops, batch) {
  const s = step1(j, teams.length), out = [], jobs = [];
  for (let i = 0; i < teams.length; i += batch) jobs.push(teams.slice(i, i + batch));
  await onThreads(j, jobs, async some => {
    (await lookAt(j, some, tops)).forEach((x, i) => { if (x) out.push({team: some[i], ...x}); });
    s.done += some.length;
  });
  return out.sort((a, b) => b.dps - a.dps);
}
/** One rotation search in one worker: it both leads and works. With `whole` it goes to the end, which guards against rare rolls
    and drops needless actions; without it the best of the time is the answer. */
async function solveAlone(w, turn, {src, carry, ready, secs, seed, whole}, stopped) {
  const begun = lineTime(turn), now = () => (lineTime(turn) - begun) / 1000;
  let best = null;
  try {
    w.pauses = turn.pauses;
    await w.start(clockStart(0));
    await w.ask({task: {src, carry, ready, lag: [0, 10], walk: false}});
    await w.ask({lead: {secs, seed, threads: 1}});
    for (;;) {
      await workerGate(turn, w, now);
      if (stopped() || !whole && now() >= secs) break;
      const o = await w.ask({next: now()});
      if (!o || o.over) break;
      const got = await w.ask({work: o}), r = await w.ask({done: {id: o.id, got, now: now()}});
      if (r.best) best = r.best.file;
      if (r.end) return r.end.file || best;
    }
  } catch {
    // stopped, or a failed fight has broken the module: what is found so far counts
    w.end();
    w.dead = true;
  }
  return best;
}
/** Score a rotation of a team in 300 fights and keep it if it is the best one there. The answer is whether it can be played. */
async function scoreFound(j, keys, rounds) {
  const m = {characters: keys.map(k => clone(j.builds[k])), rounds, dry: false}, [r] = await engineAsk({eval: {items: [played(m)], lag: [0, 10], rolls: 300, detail: true}}, 120), id = teamId(keys), was = j.rows.find(x => x.id === id);
  if (r.error || 2 * r.whole < r.each.length || was && (r.skipped > 0 || r.mean <= was.mean)) return !!was;
  const shares = Object.fromEntries(keys.map(k => [k, r.detail.characters[k] || 0]));
  if (j.main && Object.values(shares).some(v => v > shares[wholeKey(j.main)])) { if (!was) j.aside++; return true; }
  const row = {...was, id, keys, rounds, mean: r.mean, se: r.se, shares, view: undefined};
  j.rows = [...j.rows.filter(x => x.id !== id), row];
  if (row.saved) await renewSaved(j, row).catch(() => {});
  if (performance.now() - j.kept > 5000) keepHunt(j);
  drawFound();
  return true;
}
/** Search for the rotations of `teams`; `over(team)` is told of each that is ready, `start` turns one into {keys, carry, ready: [rounds]}. */
async function solveStep(j, s, teams, secs, whole, seed, over, start = t => t) {
  const text = async m => (await engineAsk({text: m})).text, crew = [];
  await onThreads(j, teams, async x => {
    let w = crew.pop();
    if (!w || w.dead) { w = await pool.make(); if (j.stop) { w.end(); return; } j.crew.add(w); }
    try {
      const t = await start(x), m = {characters: t.keys.map(k => clone(j.builds[k])), rounds: [], dry: false};
      const file = await solveAlone(w, j.turn, {src: await text(m), carry: t.carry, ready: await Promise.all(t.ready.map(rounds => text({...m, rounds}))), secs, seed, whole}, () => j.stop), ok = file && await scoreFound(j, t.keys, (await engineAsk({parse: file})).rounds);
      if (!ok && !j.stop) j.failed++;
    } catch { j.failed++; }
    if (w.dead) j.crew.delete(w); else crew.push(w);
    // one that was cut short is searched for again by Continue
    if (j.stop) return;
    over(x);
    s.done++;
    if (performance.now() - j.kept > 5000) keepHunt(j);
  });
}
async function huntSteps(j) {
  const {mates} = matesOf(j), first = j.main ? [j.main, ...j.who.filter(k => k !== j.main)] : j.who, keys = [...first, ...mates].map(wholeKey);
  await buildsFor(j, keys);
  if (j.stop) return;
  j.pool = keys.map(k => j.builds[k]);
  // rotations of the same characters in the same gear are worth keeping; those of another simulator are only a place to begin
  const same = r => r.keys.every(k => j.builds[k] && buildSum(j.builds[k]) === j.before[k]);
  j.rows = j.rows.filter(same);
  drawFound(true);
  const known = new Map([...j.ready.filter(same), ...j.rows].map(r => [r.id, r])), order = t => castOrder(t.map(key => ({key}))).map(x => x.key);
  // what is left to do: teams to search first, then the best of them by id. It is kept, so that a stopped search can go on
  if (!j.plan) {
    const far = await lookStep(j, [...allTeams(keys, first.length)], 0, j.main ? 100 : 25);
    if (j.stop) return;
    const near = await lookStep(j, far.slice(0, HUNT.close).map(x => x.team), 1, 8);
    if (j.stop) return;
    j.plan = {first: near.slice(0, HUNT.first).map(x => ({team: x.team.map(i => keys[i]), carry: keys[x.team[x.carry]]})), more: null, last: null, carry: {}};
    step1(j, j.plan.first.length);
    keepHunt(j);
  }
  const p = j.plan, seed = j.seed, now = () => j.steps.at(-1), done = list => x => { list.splice(list.indexOf(x), 1); };
  // three beginnings for each: the rounds that did best in the close look
  const start = async x => {
    const at = x.team.map(k => keys.indexOf(k)), team = order(x.team), id = teamId(team), [look] = await lookAt(j, [at], 3), carry = look ? keys[at[look.carry]] : x.carry, ready = await Promise.all((look?.files || []).map(async f => (await engineAsk({parse: f})).rounds));
    p.carry[id] = carry;
    return {keys: team, carry, ready: [...known.has(id) ? [known.get(id).rounds] : [], ...ready]};
  };
  // someone may have left the inventory since the search was stopped
  p.first = p.first.filter(x => x.team.every(k => keys.includes(k)));
  await solveStep(j, now(), [...p.first], HUNT.firstSecs, false, seed, done(p.first), start);
  if (j.stop || !j.rows.length) return;
  const best = n => bestFirst(j).slice(0, n).map(r => r.id), again = ids => ids.map(id => j.rows.find(r => r.id === id)).filter(Boolean).map(r => ({id: r.id, keys: r.keys, carry: p.carry[r.id] || (j.main ? wholeKey(j.main) : null), ready: [r.rounds]}));
  const ready1 = list => x => done(list)(x.id);
  if (!p.more) { p.more = best(HUNT.more); step1(j, p.more.length + Math.min(HUNT.last, j.rows.length)); }
  await solveStep(j, now(), again(p.more), HUNT.moreSecs, false, seed + 1, ready1(p.more));
  if (j.stop) return;
  p.last ||= best(HUNT.last);
  await solveStep(j, now(), again(p.last), HUNT.lastSecs, true, seed + 2, ready1(p.last));
}
/** Take a place in the line for the search for the strongest team; with `on` go on with the rest of the stopped one. */
async function startHunt(x, on = false) {
  if (huntWaits(x) || hunt?.running && questionKey(hunt) === questionKey(x)) return;
  x = {who: x.who, main: x.main, level: x.level};
  history.replaceState(null, '', huntLink(x));
  const turn = {hunt: x, name: () => T('Strongest team'), about: () => nameHunt(x) + (x.level > 1 ? ', ' + T('from level {0}', x.level) : ''), href: huntLink(x), here: () => !!$('st-ask') && questionKey(question()) === questionKey(x)};
  const comes = enterLine(turn);
  if (turn.state === 'waiting') { drawAsk(); $('st-cancel')?.focus({preventScroll: true}); }
  const goes = await comes, waited = document.activeElement?.id === 'st-cancel';
  if (!goes) { drawAsk(); if (waited) $('st-go')?.focus({preventScroll: true}); return; }
  // the inventory may have changed while it waited
  const why = whyNot(x, matesOf(x));
  if (why) { leaveLine(turn, {quiet: true}); drawAsk(); throw new Error(why); }
  const was = stored().find(y => questionKey(y) === questionKey(x)), found = was ? was.rows.map(({view, ...r}) => r) : [], same = !!was && sameEngine(was);
  on &&= !!was && huntGoesOn(was);
  const j = hunt = {...x, turn, id: was?.id || Date.now().toString(36), time: Date.now(), running: true, stop: false, crew: new Set(), kept: performance.now(), by: engineMark(), plan: on ? structuredClone(was.plan) : null, steps: on ? was.steps.map(s => ({...s})) : [], rows: same ? found : [], ready: same ? [] : found, builds: {...was?.builds}, before: Object.fromEntries(Object.entries(was?.builds || {}).map(([k, y]) => [k, buildSum(y)])), limits: {}, seed: (was?.seed || 0) + 3, failed: on ? was.failed : 0, aside: on ? was.aside : 0, broken: 0, end: ''};
  Object.assign(turn, {left: () => timeLeft(j), part: () => { const left = timeLeft(j), spent = lineTime(turn) / 1000; return left === null ? 0 : spent / (spent + left); }});
  if (job) job.last = false;
  if (turn.here()) { allFound = false; openRow = null; }
  // the question stays even if the page is closed before the first team
  keepHunt(j);
  drawAsk();
  drawLine();
  drawProgress();
  drawFound(true);
  // the focus follows the button that is gone, but is not taken from another place of the page
  if (turn.here() && (waited || document.activeElement === document.body)) {
    $('st-stop')?.focus({preventScroll: true});
    $('st-progress')?.scrollIntoView({block: 'nearest'});
  }
  const tick = setInterval(drawProgress, 1000);
  try {
    await huntSteps(j);
    j.end = j.stop ? 'stopped' : 'done';
  } catch (e) {
    j.end = j.stop ? 'stopped' : e.message;
  }
  clearInterval(tick);
  j.crew.forEach(w => w.end());
  j.crew.clear();
  j.running = false;
  delete j.pool;
  if (j.end === 'done') delete j.plan;
  keepHunt(j);
  // stopped before anything was found: the earlier answer is still there
  if (!j.rows.length && j.end !== 'done') { hunt = stored().find(y => y.id === j.id) || j; if (hunt.rows.length) say(T('Stopped before the first rotation was found')); }
  // Stop is gone: the focus goes to the button that starts
  const onStop = turn.here() && ($('st-progress')?.contains(document.activeElement) || j.stop && document.activeElement === document.body);
  leaveLine(turn, {failed: !['done', 'stopped'].includes(j.end), quiet: j.stop});
  drawFrame();
  drawAsk();
  drawProgress();
  drawFound();
  if (onStop) $('st-go')?.focus({preventScroll: true});
}
