'use strict';
// The rotation search of the local app: the window that starts it and the page #search that shows it. The server runs one
// search at a time (`jobs.rs`) and saves every improvement to My teams, so the page may be closed meanwhile.
// Loaded before base.js and uses its pieces when called.

let job = null;
const form = {minutes: '15', gear: true, scratch: false}; // the last choices
/** A message from the server: an English template and its values. */
const tell = v => T(...v);
const searchTitle = () => job?.running ? T('Search: {0}', job.best ? int(job.best.mean) : '…') : T('Search');

/** Start from a team: `model` and `lag` as they are played. `here`: the found rotation is written into the variant `into()`. */
function searchDialog({model: m, name, lag = [0, 10], here, into}) {
  const bad = unfit(m);
  if (bad) { say(bad.text); return; }
  const empty = !!trouble(unpack(m)), tag = T(', search');
  const pickOne = (id, label, list, now, on) => h('label', {}, h('span', {}, label), h('select', {id, onchange: e => on(e.target.value)}, list.map(([v, t]) => h('option', {value: v, selected: v === now}, t))));
  const check = (id, label, on, off, put) => h('label', {class: 'check'}, h('input', {id, type: 'checkbox', checked: on, disabled: off, onchange: e => put(e.target.checked)}), label);
  let carry = 'any', touched = false;
  const who = pickOne('se-carry', T('Main character on the field'), [['any', T('try everyone')], ...m.heroes.map(x => [x.key, hero(x.key).name])], carry, v => { carry = v; touched = true; });
  // the one who acts longest now
  if (!empty) fight(m, lag).then(d => {
    const t = {};
    for (const r of rounds(d)) for (const a of r.acts) t[a.who] = (t[a.who] || 0) + a.b - a.a;
    const k = Object.keys(t).sort((a, b) => t[b] - t[a])[0];
    if (k && !touched) who.querySelector('select').value = carry = k;
  }).catch(() => {});
  const start = guard(async () => {
    const id = here ? await into() : null;
    job = await call('/api/job/start', {model: {...m, circles: empty ? [] : m.circles}, name: here || name.endsWith(tag) ? name : name + tag, into: id, minutes: +form.minutes, gear: form.gear, scratch: form.scratch || empty, carry: carry === 'any' ? null : carry, lag});
    shut();
    go('#search');
    watchSearch();
  });
  dialog(h('div', {class: 'row spread'}, h('h2', {}, empty ? T('Search for a rotation') : T('Find a better rotation')), h('button', {type: 'button', onclick: shut}, T('Close'))),
    h('p', {class: 'dim'}, T('The search takes this team with its gear and conditions. Weapons and sets stay the same.'), ' ', here ? T('The found rotation is written right into this team.') : T('The result becomes a new variant in My teams, this one does not change.')),
    h('div', {class: 'fields two'}, pickOne('se-minutes', T('Time'), [1, 5, 15, 30, 60, 180].map(n => [String(n), n < 60 ? many(n, 'minute', 'minutes') : many(n / 60, 'hour', 'hours')]), form.minutes, v => { form.minutes = v; }), who),
    check('se-gear', T('Fit artifact stats too'), form.gear, false, v => { form.gear = v; }),
    check('se-scratch', T('Search from scratch as well, not only from the current rotation'), form.scratch || empty, empty, v => { form.scratch = v; }),
    h('p', {class: 'dim small'}, T('From scratch, a good answer usually takes 5–15 minutes.')),
    job?.running ? h('div', {class: 'note'}, h('span', {}, T('A search is already running: {0}.', job.name)), h('a', {class: 'btn', href: '#search'}, T('Open'))) : h('div', {class: 'row'}, h('button', {type: 'button', class: 'main', onclick: start}, T('Start the search'))));
}
/** From a saved variant. One without a playable rotation gets the found one. */
function searchOwn(x) {
  searchDialog({model: x.model, name: x.name, lag: x.rating?.lag, here: !!trouble(unpack(x.model)), into: async () => x.id});
}

// ---------------------------------------------------------------------------------------------
// The page

const clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
function pageSearch() {
  if (!job?.name) return [h('h1', {}, T('Rotation search')), h('section', {class: 'card none'}, h('h2', {}, T('Nothing is being searched')),
    empty(T('The search looks for a better rotation for a team and can refit its artifacts. Open a team and press “Find a better rotation”.')), h('div', {class: 'row'}, h('a', {class: 'btn main', href: '#own'}, T('My teams')), h('a', {class: 'btn', href: '#squads'}, T('Open the Base'))))];
  setTimeout(drawSearch, 0);
  return [h('h1', {}, T('Rotation search')), h('div', {class: 'split', id: 'search'})];
}
function drawSearch() {
  const box = $('search'), j = job, was = document.activeElement?.id;
  if (!box || !j) return;
  const total = j.minutes * 60, gain = j.start && j.best ? j.best.mean / j.start.mean - 1 : null, found = own.find(x => x.id === j.saved);
  const note = x => h('tr', {class: x.better ? '' : 'dim'}, h('td', {class: 'num'}, clock(x.at)), h('td', {}, tell(x.what), x.error && h('span', {class: 'small', style: 'display:block'}, x.error.length > 1 || x.mean != null ? tell(x.error) : explain(x.error[0]))), h('td', {class: 'num'}, x.mean == null ? '—' : int(x.mean)), h('td', {}, x.better ? T('new best') : ''));
  box.replaceChildren(
    h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h2', {}, j.name), h('span', {class: 'dim'}, [j.dry && T('energy ignored'), j.lag + '' !== '0,10' && (j.lag[1] ? T('delay {0}–{1} frames', ...j.lag) : T('no input delay'))].filter(Boolean).join(', '))),
      four(found ? found.model.heroes : j.heroes.map(key => ({key}))),
      h('div', {class: 'progress', role: 'img', 'aria-label': T('{0} of {1}', clock(j.elapsed), clock(total))}, h('i', {style: `width:${j.running ? Math.min(100, j.elapsed / total * 100) : 100}%`})),
      h('div', {class: 'row spread'}, h('span', {}, j.running ? tell(j.step) : tell(j.end), j.running && j.elapsed > total && h('span', {class: 'dim'}, ' ' + T('Time is up, finishing this step.'))), h('span', {class: 'num dim'}, T('{0} of {1}', clock(j.elapsed), clock(total)))),
      j.best && h('div', {class: 'row'}, h('b', {class: 'dps'}, int(j.best.mean)), h('span', {class: 'dim num'}, `± ${int(j.best.se)} DPS`), gain != null && h('span', {class: 'num ' + (gain > 0 ? 'good' : 'dim')}, gain > 0 ? T('+{0} over the start', pct(gain)) : T('not better than the start yet'))),
      j.points.length > 1 && climb(j.points, Math.max(j.elapsed, 1)),
      h('div', {class: 'row'}, found && h('a', {id: 'se-open', class: 'btn' + (j.running ? '' : ' main'), href: `#own/${squadId(found.heroes)}/${encodeURIComponent(found.id)}`}, T('Open the result')),
        found && !j.running && h('button', {id: 'se-again', onclick: () => searchOwn(found)}, T('Search further')), j.running && h('button', {id: 'se-stop', onclick: guard(async () => { job = await call('/api/job/stop', {}); drawSearch(); })}, T('Stop'))),
      j.running && empty(T('Every improvement is saved to My teams at once. You can open other pages or close this one: the search runs in the app.'))),
    h('section', {class: 'card'}, h('h2', {}, T('Attempts')), j.log.length ? h('table', {class: 'tries'}, h('tbody', {}, j.log.slice(-60).reverse().map(note))) : empty(T('No results yet.'))));
  if (was?.startsWith('se-')) $(was)?.focus();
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

let watching = false, seen = '';
/** Follow the search while it runs, on every page. */
async function watchSearch() {
  if (watching) return;
  watching = true;
  try {
    for (let lost = 0; ;) {
      try { job = await call('/api/job'); lost = 0; } catch (e) { if (++lost === 3) { say(e.message); break; } }
      const mark = job?.saved ? job.saved + job.best?.mean : '';
      if (mark && mark !== seen) {
        seen = mark;
        await loadOwn().catch(() => {});
        // an open editor of the same team takes the found rotation, unless it has changes of its own
        const {path} = at();
        if (path[0] === 'edit' && ed?.id === job.saved && !dirty() || path[0] === 'own' && (!path[1] || path[1] === squadId(job.heroes)) && !$('dialog')?.open) route();
      }
      const a = $('searching');
      if (a) a.textContent = searchTitle();
      if (at().path[0] === 'search') { if ($('search')) drawSearch(); else if (job?.name) route(); }
      if (!job?.running) break;
      await new Promise(r => setTimeout(r, 1000));
    }
  } finally { watching = false; }
}

/** Unsaved changes left by the previous page (/old) become drafts of the new editor. */
function oldDrafts() {
  for (const k of Object.keys(localStorage).filter(k => k.startsWith('draft:mine:'))) try {
    const id = k.slice(6), x = own.find(y => y.id === id);
    if (x && !draftOf(id)) localStorage.setItem(draftKey(id), JSON.stringify({model: unpack(JSON.parse(localStorage.getItem(k)))}));
    localStorage.removeItem(k);
  } catch { /* unreadable: leave it */ }
}
