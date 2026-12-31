'use strict';
// A team's page, #edit/<variant>/<tab>: a workbench, laid out after Stellar Optimizer (docs/interface.md). It has tabs for the
// team, every character and the rotation. There is nothing to open for editing, and every change is kept at
// once; saving is only for a rotation, to have a version to go back to. the damage follows, and Undo or the way back to the start take changes back. The state and its calculation are in edit.js.

// ---------------------------------------------------------------------------------------------
// Keeping

let writing = Promise.resolve(), writeAt, born; // born: the team last saved from #edit/new
/** Keep the team a moment later, so that typing does not write at every key. */
function keepSoon() {
  ed.unsaved = true;
  clearTimeout(writeAt);
  writeAt = setTimeout(keepNow, 300);
}
const nameOf = e => e.name.trim() || (e.model.characters[0] ? character(e.model.characters[0].key).name : T('New team'));
const fresh = e => !trouble(e.model) && e.result && sameModel(e.result.model, played(e.model)) && e.result.lag + '' === e.lag + '';
/** A team needs a character to be kept. The number is kept with it when it belongs to exactly this version. */
function keepNow(e = ed) {
  if (!e?.unsaved || !e.model.characters.length) return writing;
  e.unsaved = false;
  const r = e.result, body = {name: nameOf(e), model: pack(e.model), rating: fresh(e) && 2 * r.whole >= r.each.length ? {mean: r.mean, se: r.se, lag: e.lag} : null};
  return writing = writing.then(async () => {
    const was = e.id, {id} = await call('/api/save', {id: was === 'new' ? null : was, ...body});
    e.id = id;
    e.kept = body.model;
    own = [{...own.find(x => x.id === id), id, mine: true, ...body, characters: body.model.characters.map(x => x.key), dry: body.model.dry, time: Math.floor(Date.now() / 1000)}, ...own.filter(x => x.id !== id)];
    localStorage.removeItem(draftKey(was));
    keepStart(e);
    // the page was drawn with the links of a new team, so all of it is drawn again, not the head alone
    if (was === 'new') born = id;
    if (was !== id && ed === e && at().path[0] === 'edit') { history.replaceState(null, '', deskLink(id, at().path[2])); drawEditor(); }
    if (was !== id) drawFrame();
    redrawOwn();
  }).catch(err => { e.unsaved = true; say(T('The change is not saved: {0}', err.message)); });
}
addEventListener('pagehide', () => { keepNow(); });
/** Where this visit began and what the damage is compared with. It outlives a reload of the page. */
const keepStart = e => { try { sessionStorage.setItem('start:' + e.id, JSON.stringify({model: e.base, name: e.was, lag: e.wasLag, against: e.against, mark: e.mark})); } catch { /* without space it lives until the page is closed */ } };
const startOf = id => { try { return modern(JSON.parse(sessionStorage.getItem('start:' + id))); } catch { return null; } };
const deskLink = (id, tab) => '#edit/' + encodeURIComponent(id) + (tab ? '/' + tab : '');

// ---------------------------------------------------------------------------------------------
// Which artifacts make up the stats. A team keeps only their sum; the pieces are found by it.

const sumKey = v => Object.entries(v).filter(([, n]) => n).sort(([a], [b]) => a < b ? -1 : 1).map(([k, n]) => k + (+n).toFixed(3)).join();
const pieceKey = x => [x.setKey, x.slotKey, x.level, x.mainStatKey, ...x.substats.map(s => s.key + s.value)].join();
const fives = () => { try { return JSON.parse(localStorage.getItem('fives')) || {}; } catch { return {}; } };
/** Remember five pieces that nobody has to wear, such as picked ones. */
function rememberFive(list) {
  const v = Object.entries(fives()).slice(-199);
  try { localStorage.setItem('fives', JSON.stringify(Object.fromEntries([...v, [sumKey(sumOf(list)), list.map(pieceKey)]]))); } catch { /* then only the sum is shown */ }
}
/** The pieces of a build with real stats: {list, worn}, or nothing if they are not in the inventory. */
function piecesOf(x) {
  if (!x.own) return null;
  const worn = wornBy('artifacts', x.key), key = sumKey(x.own);
  if (worn.length && sumKey(sumOf(worn)) === key) return {list: worn, worn: true};
  if (x.picked?.artifacts) { const list = heldPieces(x); if (sumKey(sumOf(list)) === key) return {list, worn: false}; }
  const list = fives()[key]?.map(k => mine.artifacts.find(y => pieceKey(y) === k));
  return list?.every(Boolean) ? {list, worn: false} : null;
}
const unknownSets = names => names.length && say(T('The simulator does not know this set yet, its bonus is not counted: {0}.', names.join(', ')));
/** Take everything about the character from the inventory. */
function wearReal(k) {
  let left;
  change(m => { const x = m.characters.find(y => y.key === k); delete x.picked; left = wearMine(x); if (geared(k)) x.linked = true; });
  if (left.weapon.length) say(T('The simulator does not know {0} yet, so the weapon is left as it was.', left.weapon[0]) + (left.sets.length ? ' ' + T('Sets without a bonus: {0}.', left.sets.join(', ')) : ''));
  else unknownSets(left.sets);
}

/** The whole team at once: what they wear in the inventory, or their best builds in the Base. The rest of the team stays. */
function allMine() {
  change(m => { for (const x of m.characters) if (geared(x.key)) { delete x.picked; wearMine(x); x.linked = true; } });
  // the pressed button is gone, and the one that takes it back is in its place
  $('ed-all-base')?.focus();
}
async function allBase() {
  const e = ed, gear = new Map(await Promise.all(e.model.characters.map(x => x.key).filter(geared).map(async k => [k, await gearFor(k)])));
  if (ed === e) change(m => { m.characters = m.characters.map(x => gear.has(x.key) ? {...gear.get(x.key), ...x.off && {off: x.off}} : x); });
  $('ed-from-mine')?.focus();
}
/** What of the user's own gear is not counted as it is. It stands beside the number on every tab. */
function gapsNote() {
  const list = ed.model.characters.filter(x => x.linked).map(x => ({k: x.key, gaps: linkedGaps(x)})).filter(x => x.gaps.length), twice = sharedThings(ed.model);
  return [twice.length > 0 && h('div', {class: 'note'}, T('Two characters of this team have the same thing: {0}.', twice.join('; '))), list.length > 0 && h('details', {class: 'note calm gaps', open: !!ed.gaps, ontoggle: e => { ed.gaps = e.target.open; }}, h('summary', {id: 'ed-gaps'}, T('Not all of your gear is counted as it is: {0}', teamNames(list.map(x => x.k)))),
    h('ul', {}, list.map(x => h('li', {}, h('b', {}, character(x.k).name), ': ', x.gaps.join('; ')))))].filter(Boolean);
}

// ---------------------------------------------------------------------------------------------
// The page

let apart = false; // six separate fields even if rounds 2–6 are equal

function pageEdit(id) {
  id = id || 'new';
  // a tab of a new team that is saved by now, such as through Back: without a tab the address starts another team
  const tab = at().path[2], saved = id === 'new' && tab && own.find(x => x.id === born && (tab === 'rotation' || tab === 'analysis' || x.characters.includes(tab)));
  if (saved) history.replaceState(null, '', deskLink(id = saved.id, tab));
  if (deleted.has(id)) { history.replaceState(null, '', listHref('own')); return pageOwn(); }
  if (id !== 'new' && !own.some(x => x.id === id)) return [h('h1', {}, T('No such team')), h('a', {href: '#own'}, T('My teams'))];
  openEditor(id);
  if (!ed.result && !ed.busy) { clearTimeout(waiting); waiting = setTimeout(play, 0); }
  return [h('div', {class: 'desk-top'}, h('div', {id: 'desk-head', class: 'desk-head'}), h('div', {id: 'status', class: 'desk-bar'})), h('div', {id: 'notes', class: 'stack'}), h('div', {id: 'editor', class: 'stack'}), h('div', {id: 'result'}), h('div', {id: 'ed-after', class: 'stack'}), h('div', {id: 'ed-analysis', class: 'analysis'}, ['raise', 'pulls', 'levels', 'mates'].map(k => h('section', {id: 'ed-' + k, class: 'card stack', hidden: true})))];
}
/** The open tab: a character, 'rotation', 'analysis' or '' for the team. A replaced character hands their tab over. */
function tabNow() {
  const t = at().path[2] || '', keys = ed.model.characters.map(x => x.key), n = keys.indexOf(t);
  if (n >= 0) ed.place = n;
  if (!t || n >= 0 || (t === 'rotation' || t === 'analysis') && keys.length) return t;
  const next = keys[ed.place] || '';
  history.replaceState(null, '', deskLink(ed.id, next));
  return next;
}
function drawHead() {
  if (!$('desk-head')) return;
  const e = ed, x = own.find(y => y.id === e.id), v = x ? stacks().find(s => s.id === teamId(x.characters))?.v || [] : [], busy = document.activeElement?.id === 'ed-name';
  if (busy && $('ed-name')) return;
  $('desk-head').replaceChildren(...[
    h('div', {class: 'row named wide-name'}, h('a', {class: 'btn tool', href: listHref('own'), 'aria-label': T('Back to My teams'), title: T('Back to My teams')}, icon('back')), h('h1', {class: 'unseen'}, nameOf(e)),
      h('label', {class: 'title'}, h('input', {id: 'ed-name', 'aria-label': T('Team name'), placeholder: e.model.characters.length ? nameOf(e) : T('New team'), maxlength: 120, value: e.name, oninput: y => { e.name = y.target.value; keepSoon(); }, onblur: () => setTimeout(drawHead, 0), onkeydown: y => { if (y.key === 'Enter') y.target.blur(); }}), icon('pencil')),
      v.length > 1 && h('button', {type: 'button', class: 'choose variants', 'aria-haspopup': 'true', onclick: b => openMenu(b.currentTarget, v.map(y => ({text: y.name, note: y.rating ? int(y.rating.mean) : '—', now: y.id === e.id, on: () => go(deskLink(y.id, at().path[2]))})).concat(null, {icon: 'rows', text: T('Compare them'), on: guard(async () => { await keepNow(e); compareDialog(stacks().find(s => s.v.some(z => z.id === e.id)).v); })}), {label: T('Team variants')})}, h('span', {}, many(v.length, 'variant', 'variants')), icon('down'))),
    x && h('div', {class: 'row tight'}, tool('link', T('Share'), async b => { const at = b.currentTarget; await keepNow(e); const y = own.find(y => y.id === e.id); if (y) openMenu(at, shareItems(y), {label: T('Share')}); }, {id: 'ed-share-team', 'aria-haspopup': 'true'}))].filter(Boolean));
  fitTabs();
}
/** Where the tabs do not fit, or the head could be one line without the names, the characters who are not open show their portrait alone. */
function fitTabs() {
  const bar = document.querySelector('.desk-top .desk-bar'), head = document.querySelector('.desk-top .desk-head'), tabs = bar?.querySelector('.tabs');
  if (!tabs) return;
  tabs.classList.remove('faces');
  const error = $('ed-se');
  if (error) bar.querySelector('.against').prepend(error);
  fitNames(bar, head, tabs);
  // the error stands under the number where the tabs are beside it; on a line of its own the number has room for it
  if (error && bar.querySelector('.desk-dps').offsetTop >= tabs.offsetTop + tabs.offsetHeight) bar.querySelector('.desk-dps .dps').after(error);
}
function fitNames(bar, head, tabs) {
  if (innerWidth <= 640) return; // a phone has its own cells
  const cut = () => tabs.scrollWidth > tabs.clientWidth, below = () => bar.offsetTop >= head.offsetTop + head.offsetHeight, was = cut();
  if (!was && !below()) return;
  tabs.classList.add('faces');
  // a second line that stays anyway has room for the names
  if (!was && below()) tabs.classList.remove('faces');
}
addEventListener('resize', fitTabs);
/** After the page is in place, and after every change that is not typing. Focus stays where it was. */
function drawEditor() {
  if (!$('editor')) return;
  follow();
  const was = document.activeElement?.id, m = ed.model, tab = tabNow(), x = m.characters.find(y => y.key === tab);
  drawHead();
  $('editor').replaceChildren(...(x ? characterDesk(x) : tab === 'rotation' ? rotationDesk() : tab === 'analysis' ? analysisDesk() : teamDesk()).flat().filter(Boolean));
  // under the timeline, which stands right below the rounds it plays
  $('ed-after').replaceChildren(...tab === 'rotation' && !x && !blankRounds() ? rotationHelp() : []);
  drawStatus();
  drawResult();
  if (was) $(was)?.focus();
}
function drawStatus() {
  if (!$('status')) return;
  const e = ed, no = trouble(e.model), r = !no && e.result, whole = r && 2 * r.whole >= r.each.length, old = r && !fresh(e), was = document.activeElement?.id, tab = tabNow(), keys = e.model.characters.map(x => x.key), moved = changed(e);
  const notes = r && !old ? [r.whole < r.each.length && T('The rotation did not finish in time in {0} of {1} fights, most likely for lack of energy.', r.each.length - r.whole, r.each.length), r.skipped > 0 && T('In {0} of {1} fights some action could not be played and was skipped.', r.skipped, r.each.length)].filter(Boolean) : [];
  const fix = guard(async f => { const g = await f(clone(e.model)); if (ed === e) change(typeof g === 'function' ? g : f); });
  const saved = f => guard(async () => { await keepNow(e); const y = own.find(y => y.id === e.id); if (y) await f(y); });
  const to = (t, ...kids) => h('a', {id: 'ed-tab-' + (t || 'team'), title: keys.includes(t) && character(t).name, 'aria-label': keys.includes(t) && character(t).name, href: deskLink(e.id, t), 'aria-current': t === tab && 'page', class: keys.includes(t) ? 'who' : ''}, kids), scroll = $('status').querySelector('.tabs')?.scrollLeft;
  const still = holdStill();
  $('status').replaceChildren(
    h('nav', {class: 'tabs', 'aria-label': T('Team')}, to('', icon('team'), h('span', {}, T('Team'))), e.model.characters.map(x => to(x.key, face(x.key, 'round'), h('span', {}, character(x.key).name))),
      keys.length > 0 && keys.length < SLOTS && tool('plus', T('Add a character'), () => chooseCharacter(keys.length), {id: 'ed-more'}), keys.length > 0 && [to('rotation', icon('sort'), h('span', {}, T('Rotation'))), to('analysis', icon('tune'), h('span', {}, T('Analysis')))]),
    h('div', {class: 'desk-dps'}, h('div', {class: 'row'}, h('span', {class: 'row', 'aria-live': 'polite'},  h('b', {class: 'dps' + (old || e.busy && r ? ' old' : '')}, r ? whole ? int(r.mean) : T('unplayable') : '—'), !r && h('span', {class: 'dim num small'}, 'DPS')),
    h('span', {class: 'row tight'}, tool('undo', T('Undo'), undo, {id: 'ed-undo', disabled: !canTravel(e, e.past)}), tool('redo', T('Redo'), redo, {id: 'ed-redo', disabled: !canTravel(e, e.next)}),
      tool('dots', T('More'), b => openMenu(b.currentTarget, [
        {icon: 'people', text: T('Choose the whole team'), on: chooseTeam}, ...ed.model.characters.length ? [{icon: 'image', text: T('Team card'), on: wholeTeamCard}] : [], ...unworn().length ? [{icon: 'check', text: T('Put the picked artifacts on'), on: () => putOnDialog(unworn())}] : [], {icon: 'download', text: T('Import a team'), on: importHere}, ...moved ? [null, {icon: 'undo', text: T('Back to the start of this visit'), on: toStart}] : [], ...own.some(y => y.id === e.id) ? [null, {icon: 'copy', text: T('Duplicate'), on: saved(copyOwn)}, {icon: 'bin', text: T('Delete'), bad: true, on: saved(drop)}] : []], {label: T('More')}), {id: 'ed-dots', 'aria-haspopup': 'true'}))), h('div', {class: 'against row', 'aria-live': 'polite'}, whole && h('span', {id: 'ed-se', class: 'dim num small'}, `± ${int(r.se)} DPS`), againstLine(e, r, whole, !!e.busy || old))));
  markStale();
  fitTabs();
  if (scroll) $('status').querySelector('.tabs').scrollLeft = scroll;
  $('notes').replaceChildren(...[
    no && !no.quiet && !((tab === 'rotation' || tab === 'analysis') && no.begin) && keys.length > 0 && h('div', {class: 'note'}, h('span', {}, no.text), h('span', {class: 'row'}, no.fixes.map(([t, f], i) => h('button', {id: 'ed-fix' + i, onclick: () => fix(f)}, t)), no.begin ? h('a', {class: 'btn main', href: deskLink(e.id, 'rotation')}, T('Write a rotation')) : !unfit(e.model) && h('button', {id: 'ed-search', onclick: searchEdited}, T('Search for a rotation')))),
    !no && e.error && h('div', {class: 'note'}, h('span', {}, e.error), e.limit && e.model.characters.some(x => x.key === e.limit[0] && x.cons > e.limit[1]) && h('button', {id: 'ed-fix0', onclick: () => edit1(e.limit[0], x => { x.cons = e.limit[1]; })}, T('Calculate with C{0}', e.limit[1]))), ...notes.map(t => h('div', {class: 'note'}, t)), ...gapsNote()].filter(Boolean));
  still();
  if (was?.startsWith('ed-') && document.activeElement?.id !== was) $(was)?.focus();
}
/** On a narrow screen the line of the comparison takes room only when there is one, and it comes with the new number, a while
    after a press. The page is scrolled by as much, so that the next press finds the same button. Returns what to call once
    the head is drawn. */
function holdStill() {
  const shows = () => $('status').querySelector('.against')?.offsetHeight > 0, was = shows(), top = () => $('editor').getBoundingClientRect().top, root = document.documentElement;
  // nothing is being pressed before the first number
  if (!/\d/.test($('status').querySelector('.dps')?.textContent)) return () => {};
  // the browser would do some of this by itself when the page is scrolled, and the two would add up
  root.style.overflowAnchor = 'none';
  const from = top();
  return () => {
    if (shows() !== was) scrollBy({top: top() - from, behavior: 'instant'});
    requestAnimationFrame(() => { root.style.overflowAnchor = ''; });
  };
}
/** The line under the damage: the difference and what it is with. A press chooses another version to compare with. */
const VERSUS = {last: ['before the change', 'Before the last change'], saved: ['saved rotation', 'The saved rotation'], start: ['start of the visit', 'Start of this visit'], mark: ['chosen version', 'Chosen version']};
function againstLine(e, r, whole, busy) {
  const now = againstOf(e), start = AGAINST.start(e), same = now && sameModel(played(now), played(e.model)), known = !!now, wait = busy && h('span', {class: 'dim'}, T('Calculating…'));
  // the first version that can be played has nothing to stand beside
  if (!r || !whole && !busy || !now && (!start || sameModel(played(start), played(e.model)))) return wait && h('span', {class: 'small'}, wait);
  const vs = !busy && r.vs, kind = vs && (vs.gain[0] > vs.gain[1] ? 'good' : vs.gain[0] < -vs.gain[1] ? 'bad' : 'dim');
  return h('button', {id: 'ed-against', type: 'button', class: 'quiet small', 'aria-haspopup': 'true', title: T('What the damage is compared with. Both are played in the same fights.'), onclick: guard(x => againstMenu(x.currentTarget))},
    wait || [vs && !same && [h('b', {class: 'num ' + kind}, (vs.gain[0] > 0 ? '+' : '') + pct(vs.gain[0])), h('span', {class: 'dim'}, '·')], h('span', {class: 'dim'}, known ? T(VERSUS[e.against][0]) : T('compare'), vs && h('span', {class: 'num'}, ' ' + int(vs.mean)))], icon('down'));
}
async function againstMenu(button) {
  const e = ed, use = (k, mark) => () => { if (ed !== e) return; Object.assign(e, {against: k}, mark && {mark}); keepStart(e); play(); };
  const list = await Promise.all(Object.keys(VERSUS).map(k => [k, AGAINST[k](e)]).filter(([, v]) => v).map(async ([k, v]) => [k, await fightOf(e, v).catch(() => null)]));
  // the bar may have been drawn anew meanwhile
  button = $('ed-against');
  if (ed !== e || !button) return;
  openMenu(button, [...list.map(([k, r]) => ({text: T(VERSUS[k][1]), note: r ? int(r.mean) : T('unplayable'), now: e.against === k, on: use(k)})), {text: T('This version from now on'), on: use('mark', clone(e.model))}], {label: T('Compare the damage with')});
}
/** Everything as it was when the team was opened. Undo brings the changes back. */
function toStart() {
  const e = ed;
  Object.assign(e, {name: e.was, lag: e.wasLag});
  change(m => { for (const k in m) delete m[k]; Object.assign(m, clone(e.base)); });
  touched(true);
}
/** The last calculated version in the order of the team on the screen: {model, detail}. A fight has an order of its own. */
function asShown(e) {
  const {model, detail} = e.result, keys = e.model.characters.map(x => x.key), place = x => keys.indexOf(x.key) + 1 || SLOTS + 1;
  const m = inOrder(model, [...model.characters].sort((a, b) => place(a) - place(b))), slot = n => m.characters.findIndex(x => x.key === model.characters[n - 1]?.key) + 1 || n;
  return {model: m, detail: {...detail, line: detail.line.map(x => x.params?.unseal ? {...x, params: {...x.params, unseal: slot(x.params.unseal)}} : x)}};
}
/** The timeline of the version before the edit stays until the new one is there, and says so. */
function markStale() {
  const box = $('result')?.querySelector('.fight'), old = !!box && !!ed.result && !trouble(ed.model) && !fresh(ed);
  if (!box) return;
  box.classList.toggle('stale', old);
  const told = box.querySelector('.stale-told');
  if (old && !told) box.querySelector('.fight-told').prepend(h('span', {class: 'stale-told', role: 'status'}, T('Calculating…'))); else if (!old) told?.remove();
}
/** The timeline of the last calculated version. */
function drawResult() {
  if (!$('result')) return;
  const r = !trouble(ed.model) && ed.result, tab = tabNow(), now = r && r.detail && asShown(ed);
  // while the team is the same, a version that cannot be played leaves the last timeline of this rotation on the screen
  const e = ed, who = v => v.characters.map(x => x.key).sort().join(), title = h('h2', {class: 'unseen'}, T('Fight timeline'));
  if (now) e.shown[r.of] = now;
  const last = e.shown[idNow(e.model)], past = !now && (e.error || trouble(e.model)) && last && who(last.model) === who(e.model) && last;
  $('result').replaceChildren(...tab === 'analysis' ? [] : now ? [h('section', {class: 'card'}, title, timeline(now.model, now.detail, 2 * r.whole >= r.each.length ? r.mean : null, k => deskLink(ed.id, k), async () => r.each, tab !== '' && tab !== 'rotation', r.before))] : past ? [h('section', {class: 'card stack past'}, title, h('p', {class: 'note'}, T('This version cannot be played. Below is the last one that could.')), timeline(past.model, past.detail, null, null, null, true))] : []);
  markStale();
  drawRotations();
  drawShare();
  drawRaise();
  drawImprove();
  drawRanks();
  drawBursts();
  drawLevels();
  drawPulls();
  drawMates();
  land();
}

/** What this character adds to the damage and with what; it follows the calculation, so it is drawn apart from the gear. */
function drawShare() {
  const box = $('ed-share'), r = !trouble(ed.model) && ed.result, k = tabNow();
  if (!box) return;
  if (!r?.detail) return box.replaceChildren(empty(T('It appears once the team can be calculated.')));
  const keys = ed.model.characters.map(x => x.key), v = r.detail.characters[k] || 0, hits = r.detail.hits.filter(x => x.char === k && x.share >= .001);
  box.replaceChildren(h('div', {class: 'row'}, h('b', {class: 'num big'}, int(r.mean * v)), h('span', {class: 'dim'}, 'DPS, ' + T('{0} of the team', pct(v)))), hits.length ? h('div', {class: 'hits'}, hits.slice(0, 6).map(hitBar(hits[0].share, keys))) : empty(T('This character deals no damage of their own.')));
}

// ---------------------------------------------------------------------------------------------
// The tabs

function teamDesk() {
  const m = ed.model, keys = m.characters.map(x => x.key), shared = baseTeams.find(s => s.id === teamId(keys));
  const swap = (i, n) => change(m => moved(m.characters, i, n)), card = (x, i) => memberCard(x, {mark: sourceTag(x), press: () => pressWeapon(x), href: deskLink(ed.id, x.key), pieces: piecesOf(x)?.list, more: characterMenu(x, i, swap)});
  if (!keys.length) return [blank('team', T('Who is on the team?'), T('Any characters of the game, owned or not.') + ' ' + gearWords(), act('people', T('Choose the team'), chooseTeam, 'main'), act('download', T('Import a team'), importHere))];
  const able = !trouble(m) && !ed.error, chosen = chosenOf(m);
  return [
    (able || several(m)) && h('div', {class: 'row optimizers'}, several(m) && h('label', {}, T('Rotation'), h('select', {id: 'ed-rot-pick', onchange: v => turnTo(m => chooseRotation(m, +v.target.value))}, m.rotations.map((r, i) => h('option', {value: i, selected: i === chosen}, r.name)))), able && [!mine.artifacts.length && h('button', {id: 'ed-import', type: 'button', class: 'main', onclick: importMine}, icon('upload'), T('Import my artifacts')),
      mine.artifacts.length > 0 && h('button', {id: 'ed-pick', type: 'button', class: 'main', title: T('Finds the best artifacts from your inventory for this rotation. Levels and the rotation itself stay the same.'), onclick: () => pickEdited()}, icon('flower'), T('Pick my artifacts')),
      h('button', {id: 'ed-find', type: 'button', title: T('The search plays thousands of rotations in this browser and keeps the best.'), onclick: searchEdited}, icon('search'), T('Find a better rotation'))]),
    h('div', {class: 'members desk-members'}, m.characters.map((x, i) => dragged(card(x, i), i, swap)), keys.length < SLOTS && h('button', {id: 'ed-add', class: 'card add', onclick: () => chooseCharacter(keys.length)}, h('b', {}, '+'), T('Add a character'))),
    h('div', {class: 'row spread'}, h('div', {class: 'row'}, sourceSwitch(m), m.characters.some(x => x.picked) && h('button', {id: 'ed-all-mine', type: 'button', onclick: allMine}, icon('user'), T('Take what is worn')),
      m.characters.some(x => geared(x.key) && (x.linked || besideMine(x).gaps)) && h('button', {id: 'ed-all-base', type: 'button', onclick: guard(allBase)}, icon('base'), T('Use builds from the Base')), upgradeSwitches(m), resonanceLine(keys, true)), noteField(ed.id), shared && h('span', {class: 'row'}, h('span', {}, h('b', {}, T('In the Base: ')), T('{0} for this team, up to {1} DPS', many(shared.rotations, 'rotation', 'rotations'), int(peak(shared).mean))), baseLink(shared.id)))];
}
/** The questions stand below the editor, in their own sections; without a rotation there is nothing to ask. */
const analysisDesk = () => ed.model.rounds.some(c => c.trim()) ? [] : [blank('sort', T('These questions need a rotation'), '', h('a', {class: 'btn main', href: deskLink(ed.id, 'rotation')}, T('Write a rotation')))];
/** "Open in the Base": with the rotation on the screen if the Base has it. */
function baseLink(id) {
  const a = h('a', {class: 'btn', href: '#base/' + id}, T('Open in the Base')), m = clone(ed.model);
  baseTeam(id).then(d => { const r = baseRotation(d, m); if (r) a.href = `#base/${id}?r=${r.id}${m.dry ? '&e=none' : ''}`; }).catch(() => {});
  return a;
}
/** The user's own words about the team. They stay in this browser, beside the team and not in it. */
const notes = () => { try { return JSON.parse(localStorage.getItem('notes')) || {}; } catch { return {}; } };
const putNote = (id, text) => { const v = notes(); if (text) v[id] = text; else delete v[id]; try { localStorage.setItem('notes', JSON.stringify(v)); } catch { say(T('This browser has no space left for saved data')); } };
const noteField = id => id !== 'new' && h('label', {class: 'team-note'}, icon('pencil'), h('input', {id: 'ed-note', value: notes()[id] || '', maxlength: 500, placeholder: T('A note about the team'), 'aria-label': T('A note about the team'), oninput: e => putNote(ed.id, e.target.value)}));
/** A member's card can be dragged to another place. */
function dragged(e, i, swap) {
  e.draggable = true;
  e.addEventListener('dragstart', y => { y.dataTransfer.setData('text/member', i); y.dataTransfer.effectAllowed = 'move'; });
  e.addEventListener('dragover', y => { if (y.dataTransfer.types.includes('text/member')) y.preventDefault(); });
  e.addEventListener('drop', y => { if (!y.dataTransfer.types.includes('text/member')) return; y.preventDefault(); const from = +y.dataTransfer.getData('text/member'); if (from !== i) swap(from, i); });
  return e;
}
const characterMenu = (x, i, swap) => tool('dots', T('Actions'), b => openMenu(b.currentTarget, [{icon: 'swap', text: T('Replace'), on: () => chooseCharacter(i)}, {icon: 'image', text: T('Build card'), on: () => teamCardOf(x)}, ...tabNow() === x.key ? [] : [{icon: 'tune', text: T('Levels and gear'), on: () => go(deskLink(ed.id, x.key))}, {icon: 'user', text: T('Character page'), href: characterHref(x.key)}], ...mineCharacter(x.key) && !(x.linked && !x.picked) ? [{icon: 'user', text: T('Use my build'), on: () => wearReal(x.key)}] : [], ...i > 0 ? [{icon: 'back', text: T('Move earlier'), on: () => swap(i, i - 1)}] : [], ...i < ed.model.characters.length - 1 ? [{icon: 'next', text: T('Move later'), on: () => swap(i, i + 1)}] : [], null, {icon: 'bin', text: T('Remove {0}', character(x.key).name), bad: true, on: () => change(m => { m.characters.splice(i, 1); })}], {label: T('Actions')}), {id: `ed-${x.key}-more`, 'aria-haspopup': 'true'});

/** One character of the team, laid out like their window in the inventory. */
/** A press on the weapon of a character of the team: what a linked one holds changes in the inventory. */
function pressWeapon(x) {
  if (!x.linked || !geared(x.key)) return chooseWeapon(x);
  const k = teamKey(x.key), leave = () => { shut(); drawEditor(); };
  swapArm(k, {back: leave, team: x.key, now: heldArm(x), any: () => { $('dialog').back = null; chooseWeapon(x); }, take: j => {
    if (!x.picked?.weapon) putMine(m => giveTo(m, 'weapons', j, goodName(k)), () => {});
    else if (playsArm(x, mine.weapons[j])) edit1(x.key, y => { armWith(y, mine.weapons[j]); });
    else return say(T('The simulator does not know {0} yet, so the weapon is left as it was.', weapon(low(mine.weapons[j].key)).name));
    leave();
  }});
}
function characterDesk(x) {
  const k = teamKey(x.key), stand = standIns(x), i = ed.model.characters.indexOf(x), id = s => `ed-${x.key}-${s}`, set = (f, tag) => edit1(x.key, f, tag), worn = wornBy('artifacts', x.key), tied = !!x.linked && geared(x.key), five = piecesOf(x) || (tied ? {list: [], worn: true} : null), names = CHARACTER_TALENTS[k] || [], v = buildStats(x), arm = {key: x.weapon, level: x.arm?.[0] ?? 90, ascension: x.arm ? CAPS.indexOf(x.arm[1]) : 6, refinement: x.refine};
  const sel = (s, label, list, now, put) => h('select', {id: id(s), 'aria-label': label, onchange: e => set(y => put(y, e.target.value))}, list.map(([v, t]) => h('option', {value: v, selected: String(v) === String(now)}, t)));
  // the levels of a linked character are those of the inventory, and so is the change
  const gun = tied ? heldArm(x) : -1, inMine = f => putMine(f, drawEditor, T('Changed in the inventory.')), who = f => inMine(m => f(m.characters.find(y => low(y.key) === low(mineCharacter(x.key).key)))), held = gun >= 0 && armKey(mine.weapons[gun]) === armOf(x);
  const arms1 = (label, s, list, now, put, own) => h('select', {id: id(s), 'aria-label': label, onchange: e => tied ? inMine(m => own(m.weapons[gun], e.target.value)) : set(y => put(y, e.target.value))}, list.map(([v, t]) => h('option', {value: v, selected: String(v) === String(now)}, t)));
  const levels = now => { const list = ['90/90', ...CAPS.slice(0, -1).flatMap((c, i) => [`${c}/${CAPS[i + 1]}`, `${c}/${c}`]).reverse()]; return [...list.includes(now) ? [] : [now], ...list].map(v => [v, v]); };
  const level = {level: (x.level || [90, 90])[0], ascension: x.level ? CAPS.indexOf(x.level[1]) : 6};
  if (level.ascension < 0) level.ascension = 6;
  const left = h('div', {class: 'stack'}, h('div', {class: 'character-art', style: tint(x.key)}, cardPicture(k), picture('characters', twinKey(x.key)) || h('b', {class: 'letter'}, character(x.key).name[0]),
      h('h2', {}, icon(character(x.key).element), character(x.key).name + twin(x.key)), h('div', {class: 'row member-more'}, tool('image', T('Build card'), () => teamCardOf(x), {id: id('card')}), tool('swap', T('Replace'), () => chooseCharacter(i), {id: id('swap')}), characterLink(x.key), characterMenu(x, i, (a, b) => change(m => moved(m.characters, a, b))))),
    levelField(level, 100, () => tied ? who(c => { c.level = level.level; c.ascension = level.ascension; }) : set(y => setLevel(y, 'level', levelOf(level)), id('level'))), steps(T('Constellation'), range(0, 6, n => T('C{0}', n)), x.cons, n => tied ? who(c => { c.constellation = n; }) : set(y => { y.cons = n; }), 'c'), stand.cons && h('p', {class: 'dim small'}, T('C{0}', x.cons) + ', ' + stand.cons),
    Object.entries(TALENTS).map(([t, kind], n) => h('div', {class: 'talent', title: T('Talent levels without the constellation bonus.')}, h('span', {class: 'badge-icon'}, t === 'auto' ? icon(character(x.key).weapon) : picture('talents', `${k}_${t}`) || icon('star')), h('span', {}, h('b', {}, names[n]?.[lang === 'ru' ? 1 : 0] || T(kind)), h('span', {class: 'dim small'}, T(kind))), h('select', {id: id('t' + n), 'aria-label': T('{0}, level', T(kind)), onchange: e => { const l = +e.target.value; if (tied) who(c => { c.talent[t] = l; }); else set(y => { y.talents[n] = l; }); }}, range(1, 10, l => T('Lv.') + ' ' + l).map(([v, text]) => h('option', {value: v, selected: v === x.talents[n]}, text))))),
    h('div', {title: T('Without passives and four-piece bonuses.')}, v ? sheet(v) : empty(T('No numbers for this character yet.'))));
  const weaponCard = h('article', {class: 'gear-card'}, h('button', {id: id('weapon'), type: 'button', class: 'cover', 'aria-label': T('Change the weapon'), onclick: () => pressWeapon(x)}), armFace(arm), insteadOf(stand.weapon),
    (!tied || held) && h('div', {class: 'gear-edit'}, arms1(T('Weapon level'), 'arm', levels((x.arm || [90, 90]).join('/')), (x.arm || [90, 90]).join('/'), (y, v) => setLevel(y, 'arm', v.split('/').map(Number)), (w, v) => { const [l, cap] = v.split('/').map(Number); w.level = l; w.ascension = CAPS.indexOf(cap); }), arms1(T('Refinement'), 'refine', range(1, 5, n => 'R' + n), x.refine, (y, v) => { y.refine = +v; }, (w, v) => { w.refinement = +v; })));
  const real = !!x.own, kind = (n, on, f) => h('button', {id: id(on ? 'real' : 'standard'), 'aria-pressed': String(on === real), onclick: () => { if (on !== real) set(f); }}, n);
  // another piece: what a linked character wears changes in the inventory, anything else only in this team
  const wears = tied && !x.picked?.artifacts, leave = () => { shut(); drawEditor(); };
  const swap = (slot, back) => swapPiece(k, slot, {back, team: x.key, list: wears ? null : five?.list, take: j => {
    if (wears) putMine(m => giveTo(m, 'artifacts', j, goodName(k)), () => {});
    else { const list = [...five.list.filter(y => y.slotKey !== slot), mine.artifacts[j]]; rememberFive(list); edit1(x.key, y => unknownSets(wearArtifacts(y, list))); }
    back();
  }});
  const slot = s => {
    const j = mine.artifacts.findIndex(y => five.list.includes(y) && y.slotKey === s), back = () => { shut(); drawEditor(); };
    return j < 0 ? h('button', {id: id('slot-' + s), type: 'button', class: 'gear-none', onclick: () => swap(s, back)}, icon(s), h('span', {}, T('Choose: {0}', T(SLOT[s])))) : pieceCard(j, {open: {name: T('Choose: {0}', T(SLOT[s])), on: () => swap(s, back)}});
  };
  const main = {flower: 'hp', plume: 'atk', sands: x.sands, goblet: x.goblet, circlet: x.circlet};
  const plain = s => { const suit = suitOf(x, s), m = GOOD_OF[main[s]]; return h('article', {class: 'gear-card plain'}, h('div', {class: 'pic ' + (suit ? 'r5' : 'any')}, suit && picture('sets', `${suit}_${s}`) || icon(s), m && h('span', {class: 'chip-main'}, statIcon(main[s]), figure(m, mainValue({mainStatKey: m, rarity: 5, level: 20})))),
    h('div', {class: 'plain-text'}, h('span', {class: 'dim small'}, T(SLOT[s])), meta[s] ? sel(s, `${T(SLOT[s])}: ${T('Main stat')}`, meta[s].map(k => [k, stat(k)]), x[s], (y, v) => { y[s] = v; }) : h('b', {}, stat(main[s])))); };
  const sum = x.free.reduce((a, b) => a + b);
  const rolls = h('section', {class: 'card'}, h('h3', {title: T('Free rolls on top of two in every stat')}, T('Free rolls'), h('span', {class: sum === ROLLS ? 'dim' : 'warn'}, ' ' + T('{0} of {1}', sum, ROLLS))),
    h('div', {class: 'subs wide-subs'}, meta.subs.map((s, n) => h('div', {class: x.free[n] ? '' : 'dim'}, h('span', {}, statIcon(s), ' ', stat(s)),
      h('button', {id: id('less' + n), 'aria-label': T('{0}: fewer', stat(s)), disabled: !x.free[n], onclick: () => set(y => { y.free[n]--; }, id('rolls'))}, '−'), h('b', {class: 'num'}, x.free[n]),
      h('button', {id: id('more' + n), 'aria-label': T('{0}: more', stat(s)), disabled: x.free[n] >= room(x, n) || sum >= ROLLS, onclick: () => set(y => { y.free[n]++; }, id('rolls'))}, '+')))));
  const right = h('div', {class: 'stack'},
    h('div', {class: 'row spread'}, h('div', {class: 'row'}, h('h3', {}, T('Gear')), sourceSwitch(ed.model, x), tied && h('span', {class: 'dim small'}, x.picked ? T('Picked from the inventory for this team') : T('As worn in the inventory; a change here changes it there')), !tied && (real || worn.length > 0) && h('div', {class: 'seg', role: 'group', 'aria-label': T('Artifacts')}, kind(T('Standard'), false, y => { delete y.own; }), kind(T('Mine'), true, y => { if (worn.length) unknownSets(wearArtifacts(y, worn)); }))),
      h('div', {class: 'row'}, h('button', {id: id('build'), type: 'button', 'aria-haspopup': 'true', onclick: e => buildMenu(x, e.currentTarget)}, T('Build'), icon('down')), h('span', {class: 'row tight'}, x.sets.map(suitTile), h('span', {class: 'dim'}, setsName(x))), !real && !tied && h('button', {id: id('sets'), type: 'button', onclick: () => chooseSets(x)}, icon('swap'), T('Change the sets')), !real && !tied && x.sets.length === 1 && sel('count', T('Set pieces'), [[4, '4×'], [2, '2×']], x.sets[0].count, (y, v) => { y.sets[0].count = +v; }),
        mineCharacter(x.key) && !(tied && !x.picked) && h('button', {id: id('mine'), type: 'button', title: T('Level, constellation, talents, weapon and artifacts from the game, with their real stats.'), onclick: () => wearReal(x.key)}, icon('user'), T('Use my build')), mine.artifacts.length > 0 && !trouble(ed.model) && !ed.error && h('button', {id: 'ed-pick', type: 'button', onclick: () => pickEdited(x.key)}, icon('flower'), T('Pick my artifacts')))),
    real && !five?.worn && h('div', {class: 'note calm'}, h('span', {}, five ? T('These artifacts are picked for this team, the character wears others.') : T('These artifacts are no longer in the inventory as they were, so only their sum is known.')), h('span', {class: 'row'}, five && h('button', {id: id('put'), type: 'button', onclick: () => putOnDialog([x.key])}, icon('check'), T('Put these on')), worn.length > 0 && h('button', {id: id('worn'), type: 'button', onclick: () => set(y => unknownSets(wearArtifacts(y, worn)))}, T('Take what is worn')))),
    h('div', {class: 'gear-six'}, weaponCard, real || tied ? five ? Object.keys(SLOT).map(slot) : h('section', {class: 'card sum'}, h('h3', {}, T('Stats from artifacts')), kv(ownStats(x.own))) : Object.keys(SLOT).map(plain)),
    h('div', {class: 'facts'}, !real && !tied && rolls, h('section', {class: 'card'}, h('h3', {}, T('Damage of the character')), h('div', {id: 'ed-share', class: 'stack'}))), real && five && h('section', {id: 'ed-improve', class: 'card'}), h('section', {id: 'ed-ranks', class: 'card'}));
  return [h('div', {class: 'character-window character-desk'}, left, right)];
}

/** Nothing is written and nobody asked to write: ways to begin are shown instead of the rounds. */
const blankRounds = () => !ed.writing && !ed.model.rounds.some(c => c.trim()) && !unfit(ed.model);
function rotationDesk() {
  const e = ed, m = e.model, [, ...rest] = m.rounds, twin = !apart && rest.every(c => c === rest[0]), begin = blankRounds();
  const mode = (n, on, f) => h('button', {id: 'ed-mode' + n, 'aria-pressed': String(on), onclick: f}, n);
  const bar = h('div', {class: 'row spread'}, h('div', {class: 'row strip'},
    h('label', {title: T('Normal: the fight starts with full energy and enemies drop some. From zero: neither.')}, T('Energy'), h('select', {id: 'ed-dry', onchange: x => change(m => { m.dry = x.target.value === '1'; })}, [T('normal'), T('from zero')].map((t, i) => h('option', {value: i, selected: +m.dry === i}, t)))),
    h('label', {}, T('Input delay'), h('select', {id: 'ed-lag', onchange: x => { e.lag = LAGS[x.target.value]; touched(false); }}, LAGS.map((l, i) => h('option', {value: i, selected: l + '' === e.lag + ''}, l[1] ? T('{0}–{1} frames', ...l) : T('none')))))),
    !begin && h('div', {class: 'row'}, h('button', {id: 'ed-find', type: 'button', onclick: searchEdited}, icon('search'), T('Find a better rotation')), looksBar(), h('div', {class: 'seg', role: 'group', 'aria-label': T('Rounds')},
      mode(T('First and the rest'), twin, () => { apart = false; change(m => { for (let i = 2; i < 6; i++) m.rounds[i] = m.rounds[1]; }); drawEditor(); }), mode(T('All six'), !twin, () => { apart = true; drawEditor(); }))));
  return [rotationPicker(), bar, begin ? beginRotation() : [h('div', {class: 'rounds'}, twin ? [roundField(0, 0), roundField(1, 5)] : m.rounds.map((_, i) => roundField(i, i)))]].flat();
}
/** Trials of the bursts and how to write a round. */
function rotationHelp() {
  return [h('section', {id: 'ed-bursts', class: 'card stack', hidden: true}), h('details', {class: 'card'}, h('summary', {}, T('How to write a round')), h('p', {}, T('Click a round and press 1–4 for a character, then E, Q, N, C, D, J, W. Shift with E holds the skill, Shift with Q waits for the burst to be ready. Backspace takes the last action back. Turns and single actions can be dragged.')),
      h('p', {}, T('In gcsl, turns are separated by semicolons, actions of one turn by commas: '), h('code', {}, 'yaemiko skill, skill; danica burst; anastasya skill[hold=1], attack:3, burst')),
      h('p', {}, h('code', {}, 'burst?'), T(' is a burst only if it is ready, '), h('code', {}, 'burst?1'), T(' one that waits for it up to 1 second, '), h('code', {}, 'attack:5'), T(' five normal attacks, '), h('code', {}, 'wait(20)'), T(' a pause of 20 frames.')),
      h('p', {}, T('A condition: '), h('code', {}, 'if .yaemiko.skill.cd == 0 { yaemiko skill; } else { danica burst; }'), T('. A loop: '), h('code', {}, 'while .yaemiko.skill.cd > 0 { wait(1); }')),
      h('p', {}, T('The same in Stellar: '), h('code', {}, 'Yae E E -> Danica Q? -> Anastasya hE N3 Q'), ', ', h('code', {}, 'Q?/N3'), ', ', h('code', {}, 'Q?1'), ', ', h('code', {}, 'Q?(Yae E>0.5)'), T(' while more than 0.5 s of the cooldown of her skill is left'), ', ', h('code', {}, '[Q E]?/[N3 N3]'), ', ', h('code', {}, '3[N3 CA]'), ', ', h('code', {}, 'W1.5'), ', ', h('code', {}, '{if .yaemiko.skill.cd == 0: Yae E | Danica Q}'), ', ', h('code', {}, '{while .yaemiko.skill.cd > 0: Yae W1f}')),
      h('p', {}, T('In every round each character must use a skill or a burst at least once.')))];
}
