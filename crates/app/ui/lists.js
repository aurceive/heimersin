'use strict';
// Lists of what the user owns: characters, weapons and artifacts, laid out after Stellar Optimizer (docs/interface.md).
// The data and its file are in mine.js; loaded before base.js and uses its pieces when called.

// ---------------------------------------------------------------------------------------------
// Pieces every list shares

/** Top of a page: its name, how many there are, and what can be done. */
const pageHead = (title, count, ...actions) => h('div', {class: 'page-head'}, h('h1', {}, title, count != null && h('span', {class: 'num'}, int(count))), h('div', {class: 'row'}, actions));
const act = (ic, text, onclick, cls = '') => h('button', {type: 'button', class: cls, onclick}, icon(ic), text);
/** A button that is an icon only; its name is read out and shown on hover. */
const tool = (ic, name, onclick, more = {}) => h('button', {type: 'button', 'aria-label': name, title: name, onclick, ...more, class: 'tool ' + (more.class || '')}, icon(ic));
const searchField = (label, value, on) => h('label', {class: 'find'}, icon('search'), h('input', {type: 'search', placeholder: label, 'aria-label': label, value, oninput: e => on(e.target.value)}));
/** Several of a kind at once; none pressed is all of them. `list` is [[key, icon or text, name]]. */
function toggles(list, set, redraw, label) {
  return h('div', {class: 'toggles', role: 'group', 'aria-label': label}, list.map(([k, face, name]) => h('button', {type: 'button', 'data-key': k, 'aria-pressed': String(set.has(k)), 'aria-label': name, title: name, onclick: e => {
    if (!set.delete(k)) set.add(k);
    if (set.size === list.length) set.clear();
    for (const [i, b] of [...e.currentTarget.parentNode.children].entries()) b.setAttribute('aria-pressed', String(set.has(list[i][0])));
    redraw();
  }}, face)));
}
/** Beside every choice, how many of `list` it would leave; `of(x)` gives the choices x belongs to. */
function tally(group, list, of) {
  const n = new Map();
  for (const x of list) for (const k of of(x)) n.set(String(k), (n.get(String(k)) || 0) + 1);
  for (const b of group.children) b.dataset.n = int(n.get(b.dataset.key) || 0);
}
const elementToggles = (set, redraw) => toggles(Object.entries(ELEMENT).map(([k, n]) => [k, icon(k), T(n)]), set, redraw, T('Element'));
const classToggles = (set, redraw) => toggles(Object.entries(CLASS).map(([k, n]) => [k, icon(k), T(n)]), set, redraw, T('Weapon type'));
const starToggles = (list, set, redraw) => toggles(list.map(n => [n, [String(n), icon('star')], T('{0} stars', n)]), set, redraw, T('Rarity'));

/** A list of choices under a button: [{icon, face, text, on, href, now, note, bad}], `null` draws a line. A long one gets a search field. */
let menuOpen;
function openMenu(button, items, {label, search} = {}) {
  const again = menuOpen?.button === button;
  menuOpen?.close();
  if (again) return;
  const list = h('div', {class: 'menu-list'}), box = h('div', {class: 'menu', role: 'dialog', 'aria-label': label || button.getAttribute('aria-label') || button.textContent});
  const draw = (w = '') => list.replaceChildren(...items.filter(x => !w || x && x.text.toLowerCase().includes(w)).map(x => x === null ? h('hr') : typeof x === 'string' ? h('p', {class: 'dim small'}, x)
    : h(x.href ? 'a' : 'button', {type: !x.href && 'button', href: x.href, lang: x.lang, 'aria-pressed': x.now !== undefined && String(!!x.now), class: x.bad && 'bad', onclick: () => { close(); button.focus({preventScroll: true}); x.on?.(); }}, x.face || x.icon && icon(x.icon), h('span', {}, x.text), x.note && h('span', {class: 'dim small'}, x.note), x.now && icon('check'))));
  const place = () => {
    const r = button.getBoundingClientRect(), b = box.getBoundingClientRect();
    box.style.left = Math.max(8, Math.min(innerWidth - b.width - 8, r.right - b.width > 8 && r.left + b.width > innerWidth - 8 ? r.right - b.width : r.left)) + 'px';
    box.style.top = (r.bottom + b.height + 12 > innerHeight && r.top > b.height + 12 ? r.top - b.height - 6 : r.bottom + 6) + 'px';
  };
  const out = e => { if (!box.contains(e.target) && !button.contains(e.target)) close(); }, key = e => {
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); button.focus(); }
    const all = [...list.querySelectorAll('a,button')], i = all.indexOf(document.activeElement);
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); all[(i + (e.key === 'ArrowDown' ? 1 : -1) + all.length) % all.length]?.focus(); }
  };
  const close = () => { menuOpen = null; box.remove(); button.setAttribute('aria-expanded', 'false'); removeEventListener('pointerdown', out, true); removeEventListener('keydown', key, true); removeEventListener('resize', close); removeEventListener('hashchange', close); };
  menuOpen = {button, close};
  draw();
  box.append(...[search && searchField(search, '', v => draw(v.trim().toLowerCase())), list].filter(Boolean));
  // inside an open dialog the menu must be part of it, or it stays below
  (button.closest('dialog') || document.body).append(box);
  button.setAttribute('aria-expanded', 'true');
  place();
  (box.querySelector('input') || box.querySelector('[aria-pressed=true]') || box.querySelector('a,button'))?.focus({preventScroll: true});
  addEventListener('pointerdown', out, true);
  addEventListener('keydown', key, true);
  addEventListener('resize', close);
  addEventListener('hashchange', close);
}
/** A window of tiles to choose one from: {key, face, text, note, now, words}. It opens over another window and leaves it as it was. */
function tilePick({title, list, search, on}) {
  const box = h('div', {class: 'squares'}), d = h('dialog', {class: 'pick-window' + (list.length > 24 ? ' many' : ''), 'aria-label': title});
  const take = x => { d.close(); on(x.key); };
  const fill = (q = '') => {
    const some = list.filter(x => q.toLowerCase().split(/\s+/).filter(Boolean).every(w => `${x.text} ${x.words || ''}`.toLowerCase().includes(w)));
    box.replaceChildren(...some.map(x => h('button', {type: 'button', class: 'character-square', title: x.text, 'aria-pressed': String(!!x.now), onclick: () => take(x)}, x.face, h('span', {}, x.text), x.note && h('span', {class: 'dim small num'}, x.note))), ...some.length ? [] : [empty(T('Nothing found.'))]);
  };
  const field = search && searchField(search, '', fill), close = tool('close', T('Close'), () => d.close());
  d.append(h('div', {class: 'dialog-head'}, h('h2', {}, title), close), ...field ? [field] : [], box);
  const beyond = e => { const r = d.getBoundingClientRect(); return e.target === d && (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom); };
  let outside = false;
  d.addEventListener('pointerdown', e => { outside = beyond(e); });
  d.addEventListener('click', e => { if (outside && beyond(e)) d.close(); });
  d.addEventListener('keydown', e => {
    const all = [...box.querySelectorAll('button')], i = all.indexOf(document.activeElement), across = all.filter(b => b.offsetTop === all[0].offsetTop).length;
    if (e.key === 'Enter' && field?.contains(e.target) && all.length) { e.preventDefault(); all[0].click(); return; }
    const to = i < 0 ? e.key === 'ArrowDown' ? 0 : -1 : {ArrowRight: i + 1, ArrowLeft: i - 1, ArrowDown: i + across, ArrowUp: i - across}[e.key] ?? -1;
    if (all[to]) { e.preventDefault(); all[to].focus(); }
  });
  const leave = () => d.close();
  addEventListener('hashchange', leave);
  d.addEventListener('close', () => { removeEventListener('hashchange', leave); d.remove(); syncGuard(); });
  fill();
  document.body.append(d);
  d.showModal();
  syncGuard();
  const now = box.querySelector('[aria-pressed=true]');
  now?.scrollIntoView({block: 'center'});
  // on a phone the field would bring up the keyboard over the tiles
  (field && matchMedia('(hover:hover)').matches ? field.querySelector('input') : now || box.querySelector('button') || close).focus({preventScroll: true});
}
/** The button that shows the choice and opens the tiles: `look` is its content (a bare span is kept, to be redrawn later), `pick()` gives the options of the window. */
const tileButton = (label, look, pick, attrs = {}) => h('button', {type: 'button', class: 'choose', 'aria-haspopup': 'dialog', 'aria-label': label, ...attrs, onclick: () => tilePick({title: label, ...pick()})}, look instanceof Node && !look.className ? look : h('span', {}, look), icon('down'));
const iconTile = (ic, cls = '') => h('span', {class: 'tile icon-tile ' + cls}, ic);
const setTile = k => h('span', {class: 'tile'}, picture('sets', k + '_flower') || picture('sets', k + '_circlet') || icon('flower'));
const suitWords = k => `${suits[k]?.ru || ''} ${suits[k]?.en || ''}`;
const characterTile = k => h('span', {class: 'tile r' + (everyone[k]?.rarity || 5), style: tint(k)}, picture('characters', twinKey(k)) || h('b', {class: 'letter'}, character(k).name[0]), icon(character(k).element, 'corner'));
const characterOption = k => ({key: k, face: characterTile(k), text: character(k).name, words: `${character(k).ru} ${character(k).en}`});
const statOption = k => ({key: k, face: iconTile(statIcon(GOOD_STAT[k])), text: stat(GOOD_STAT[k])});
/** What a list is sorted by, and which way. `state` holds `sort` and `up`. */
function sorter(list, state, redraw) {
  const name = h('span'), way = tool('arrow', '', () => { state.up = !state.up; draw(); redraw(); });
  const draw = () => {
    name.textContent = list.find(x => x[0] === state.sort)[1];
    const n = state.up ? T('Ascending') : T('Descending');
    way.title = n;
    way.setAttribute('aria-label', n);
    way.classList.toggle('up', state.up);
  };
  draw();
  return h('div', {class: 'joined'}, h('button', {type: 'button', 'aria-haspopup': 'true', onclick: e => openMenu(e.currentTarget, list.map(([k, text]) => ({text, now: k === state.sort, on: () => { state.sort = k; draw(); redraw(); }})), {label: T('Sort by')})}, icon('sort'), name, icon('down')), way);
}
/** The row above a list: `find` on the left, how many are shown and the order on the right. Returns it with `count`, called on every redraw. */
function listBar(find, end, reset, ...more) {
  const n = h('span', {class: 'dim num', role: 'status'}), again = act('undo', T('Reset'), reset, 'quiet');
  const row = h('div', {class: 'list-bar'}, find, h('div', {class: 'row end'}, n, again, h('div', {class: 'row order'}, end, more)));
  return {row, count: (shown, all) => { n.textContent = shown === all ? '' : T('{0} of {1}', int(shown), int(all)); again.hidden = shown === all; }};
}
/** Cards are added as the list is scrolled: an inventory holds thousands. */
function grow(box, list, card, step = 60) {
  let n = 0;
  box.watch?.disconnect();
  box.replaceChildren();
  const end = h('i', {class: 'end-of-list'});
  const more = () => { end.remove(); box.append(...list.slice(n, n + step).map(card)); n += step; if (n < list.length) box.append(end); };
  more();
  if (n >= list.length) return;
  box.watch = new IntersectionObserver(v => { if (v.some(x => x.isIntersecting)) { more(); if (n < list.length) { box.watch.unobserve(end); box.watch.observe(end); } else box.watch.disconnect(); } }, {rootMargin: '900px'});
  box.watch.observe(end);
}
const nothing = reset => h('div', {class: 'none'}, h('h2', {}, T('Nothing found.')), h('div', {class: 'row'}, act('undo', T('Reset the filters'), reset)));
const blank = (ic, title, text, ...actions) => h('section', {class: 'none'}, h('span', {class: 'badge-icon'}, icon(ic)), h('h2', {}, title), empty(text), h('div', {class: 'row'}, actions));

/** A card that follows the pointer over `e`; on touch screens the same is behind a click. */
function hint(e, make) {
  e.addEventListener('pointerenter', v => {
    if (v.pointerType !== 'mouse') return;
    $('hint')?.remove();
    const box = h('div', {id: 'hint'}, make()), r = e.getBoundingClientRect();
    (e.closest('dialog') || document.body).append(box);
    const b = box.getBoundingClientRect();
    box.style.left = Math.max(8, Math.min(innerWidth - b.width - 8, r.left + r.width / 2 - b.width / 2)) + 'px';
    box.style.top = (r.top > b.height + 12 ? r.top - b.height - 8 : r.bottom + 8) + 'px';
  });
  e.addEventListener('pointerleave', () => $('hint')?.remove());
  return e;
}
addEventListener('hashchange', () => $('hint')?.remove());

/** Change what is owned without redrawing the page; `undo` puts it back. */
function putMine(f, done, text) {
  const was = mine;
  try {
    const next = structuredClone(mine);
    f(next);
    keepMine(next);
  } catch (e) { return say(e.message); }
  done();
  drawFrame();
  if (text) say(text, T('Undo'), () => { keepMine(was); done(); drawFrame(); });
}
/** Give the thing number `i` to a character; what they had goes to the former wearer, as in the game. */
function giveTo(m, part, i, who) {
  const x = m[part][i], was = x.location, same = y => part === 'weapons' || y.slotKey === x.slotKey;
  if (who) for (const y of m[part]) if (y !== x && y.location && wearer(y.location) === wearer(who) && same(y)) y.location = was;
  x.location = who;
}
/** Who wears it: their face and name lead to them, and a button beside gives the thing to another. */
function wearerButton(part, i, done) {
  const x = mine[part][i], cls = part === 'weapons' && arms[low(x.key)]?.class;
  const give = () => {
    const own = mine.characters.map(c => ({c, k: low(c.key)})).filter(({k}) => everyone[k] && (!cls || everyone[k].weapon === cls)).sort((a, b) => newer(a.k, b.k));
    tilePick({title: T('Who wears it'), search: own.length > 8 && T('Name'), list: [{key: '', face: iconTile(icon('bag')), text: T('Inventory'), now: !x.location}, ...own.map(({c, k}) => ({...characterOption(k), key: wearer(c.key) === 'traveler' ? 'Traveler' : c.key, now: !!x.location && whose(x) === k}))], on: to => putMine(m => giveTo(m, part, i, to), done)});
  };
  if (!x.location) return h('button', {type: 'button', class: 'who-wears', 'aria-haspopup': 'dialog', onclick: give}, h('span', {class: 'badge-icon'}, icon('bag')), h('span', {class: 'dim'}, T('Inventory')), icon('down'));
  const k = whose(x), who = [face(k, 'round'), h('span', {}, character(k).name)];
  return h('span', {class: 'wearer'}, everyone[k] ? h('a', {class: 'btn who-wears', href: characterHref(k)}, who) : h('span', {class: 'who-wears'}, who), tool('swap', T('Give to another'), give, {class: 'give', 'aria-haspopup': 'dialog'}));
}
const lockButton = (part, i, done) => tool(mine[part][i].lock ? 'lock' : 'unlock', mine[part][i].lock ? T('Locked') : T('Unlocked'), () => putMine(m => { m[part][i].lock = !m[part][i].lock; }, done), {class: 'lock', 'aria-pressed': String(!!mine[part][i].lock)});
const deleteButton = (part, i, name, done) => { const x = mine[part][i]; return tool('bin', x.lock ? T('Locked: unlock it to delete') : T('Delete'), () => putMine(m => m[part].splice(i, 1), done, T('Deleted: {0}', name)), {class: 'risky', disabled: !!x.lock}); };

// ---------------------------------------------------------------------------------------------
// Characters

const CONS = ['#8a8580', '#62b35a', '#2f9dc4', '#5b8fd0', '#8578e6', '#c763da', '#c763da'];
const consBadge = n => h('span', {class: 'tag cons-' + n, style: `--k:${CONS[n]}`}, T('C{0}', n));
const levelTag = n => h('span', {class: 'tag' + (n < 80 ? ' low' : n < 90 ? ' mid' : '')}, h('small', {}, T('Lv.')), n);
const talentTag = v => h('span', {class: 'tag', title: T('Talents: attack, skill, burst')}, v.join(' · '));
const stars = n => h('span', {class: 'stars', role: 'img', 'aria-label': T('{0} stars', n)}, '★'.repeat(n));
const cardPicture = k => picture('cards', twinKey(k)) || null;

/** Six squares: the weapon and the artifacts, with what stands out on each. */
function gearTiles(k) {
  const w = wornBy('weapons', k)[0], worn = wornBy('artifacts', k);
  return h('div', {class: 'tiles'}, w ? hint(h('span', {class: `tile r${arms[low(w.key)]?.rarity || 1}`}, picture('weapons', low(w.key)), h('b', {class: w.level < 90 && 'low'}, w.level < 90 ? w.level : 'R' + w.refinement)), () => armFace(w)) : h('span', {class: 'tile no'}, icon(everyone[k]?.weapon || 'blade')),
    Object.keys(SLOT).map(s => { const a = worn.find(x => x.slotKey === s); return a ? hint(h('span', {class: 'tile r' + a.rarity}, setPicture(a), h('b', {class: a.level < 4 * a.rarity && 'low'}, a.level < 4 * a.rarity ? '+' + a.level : statIcon(GOOD_STAT[a.mainStatKey]))), () => pieceFace(a)) : h('span', {class: 'tile no'}, icon(s)); }));
}
function setLine(k) {
  const n = {};
  for (const a of wornBy('artifacts', k)) n[low(a.setKey)] = (n[low(a.setKey)] || 0) + 1;
  const full = Object.entries(n).filter(x => x[1] > 1).sort((a, b) => b[1] - a[1]);
  return full.length ? full.map(([s, n], i) => [i > 0 && ' · ', h('b', {}, (n > 3 ? 4 : 2) + '× '), setName(s)]) : Object.keys(n).length ? T('No set effect') : T('No artifacts');
}
const characterView = {all: null, q: '', el: new Set(), kind: new Set(), star: new Set(), sort: 'level', up: false};
/** Matching is by word starts, in both languages. */
const called = (x, q) => q.toLowerCase().split(/[\s,]+/).filter(Boolean).every(w => `${x.name} ${x.ru} ${x.en}`.toLowerCase().split(/[\s('"«-]+/).some(n => n.startsWith(w)));

function pageCharacters() {
  const has = {}, v = characterView, box = h('div', {class: 'stack'}), all = v.all ?? !mine.characters.length;
  for (const s of baseTeams) for (const k of s.characters) { const b = has[k] ||= {n: 0, best: 0}; b.n++; b.best = Math.max(b.best, peak(s).mean); }
  const card = x => {
    const c = mineCharacter(x.key), b = has[x.key];
    const teams = b ? h('a', {class: 'teams-of', href: '#base?c=' + x.key, title: T('Teams in the Base')}, icon('team'), many(b.n, 'team', 'teams'), h('b', {}, int(b.best))) : !c && h('span', {class: 'dim'}, T('no teams yet'));
    return h('article', {class: 'character-card' + (c ? '' : ' far'), style: tint(x.key)}, h('a', {class: 'cover', href: characterHref(x.key) + listHref('characters').slice('#characters'.length), 'aria-label': c ? T('{0}: yours, C{1}', x.name, c.constellation) : x.name}),
      h('div', {class: 'character-top'}, cardPicture(x.key), picture('characters', twinKey(x.key)) || h('b', {class: 'letter'}, x.name[0]), h('div', {}, h('h3', {}, icon(x.element), x.name, favs.has(x.key) && icon('heart', 'liked')), stars(x.rarity), c && h('div', {class: 'tags'}, levelTag(c.level), consBadge(c.constellation), talentTag(['auto', 'skill', 'burst'].map(t => c.talent[t]))))),
      c && gearTiles(x.key), h('div', {class: 'character-foot'}, c && h('span', {class: 'dim cut'}, setLine(x.key)), teams));
  };
  const level = x => mineCharacter(x.key)?.level || 0, cons = x => mineCharacter(x.key)?.constellation ?? -1;
  const by = {level: (a, b) => level(a) - level(b) || a.rarity - b.rarity || cons(a) - cons(b), cons: (a, b) => cons(a) - cons(b) || level(a) - level(b), star: (a, b) => a.rarity - b.rarity, base: (a, b) => (has[a.key]?.best || 0) - (has[b.key]?.best || 0), age: (a, b) => -newer(a.key, b.key)};
  const list = Object.values(everyone).filter(x => all || mineCharacter(x.key));
  const reset = () => { Object.assign(v, {q: '', el: new Set(), kind: new Set(), star: new Set()}); route(); };
  const fill = () => {
    const some = list.filter(x => called(x, v.q) && (!v.el.size || v.el.has(x.element)) && (!v.kind.size || v.kind.has(x.weapon)) && (!v.star.size || v.star.has(x.rarity)));
    some.sort((a, b) => favs.has(b.key) - favs.has(a.key) || (v.up ? 1 : -1) * by[v.sort](a, b) || newer(a.key, b.key));
    bar.count(some.length, list.length);
    keepList();
    const own = some.filter(x => mineCharacter(x.key)), rest = some.filter(x => !mineCharacter(x.key));
    box.replaceChildren(...[own.length > 0 && rest.length > 0 && h('h2', {}, T('Mine'), h('span', {class: 'dim num'}, ' ' + own.length)), own.length > 0 && h('div', {class: 'cards'}, own.map(card)), own.length > 0 && rest.length > 0 && h('h2', {}, T('Others'), h('span', {class: 'dim num'}, ' ' + rest.length)), rest.length > 0 && h('div', {class: 'cards'}, rest.map(card)), !some.length && (list.length ? nothing(reset) : blank('people', T('No characters yet'), T('Import your inventory from a GOOD file or add characters by hand. The Base works without it.'), act('upload', T('Import'), importMine, 'main'), act('plus', T('Add character'), addCharacter)))].filter(Boolean));
  };
  const which = whichSwitch(v, all);
  const bar = listBar([which, searchField(T('Search characters'), v.q, q => { v.q = q; fill(); }), elementToggles(v.el, fill), classToggles(v.kind, fill), starToggles([5, 4], v.star, fill)], sorter([['level', T('Level')], ['cons', T('Constellation')], ['star', T('Rarity')], ['base', T('DPS in the Base')], ['age', T('Release')]], v, fill), reset);
  fill();
  return [inventoryTabs('characters'), pageHead(T('Characters'), list.length, fileButtons(), act('plus', T('Add character'), addCharacter, 'main')), bar.row, box];
}
/** Import and export: the same pair on every page of own things. */
const fileButtons = () => [act('upload', T('Import'), importMine, 'file'), hasMine() && h('button', {type: 'button', class: 'file', onclick: exportMine, title: localStorage.getItem('mine:copy') ? T('Kept in this browser only. There are changes since the last file: export a copy.') : T('A copy of everything you own as a GOOD file')}, icon('download'), T('Export'), localStorage.getItem('mine:copy') && h('i', {class: 'dot'}))];

/** Characters in small squares, the way the game's own lists are. `on(key)` gets the choice, `off(key)` tells why one cannot be chosen.
    With `team`, a list of keys, several are chosen: they stand below in their places and `on` gets the list. */
function characterGrid(title, {on, off = () => '', list, now, note, mineFirst, team: got}) {
  const v = {q: '', el: new Set(), kind: new Set(), star: new Set()}, box = h('div', {class: 'stack'}), all = (list || Object.values(everyone)).sort((a, b) => newer(a.key, b.key)), fav = k => favs.has(teamKey(k));
  const one = x => { const why = off(x.key); return h('button', {type: 'button', class: 'character-square', title: x.name + (why && ': ' + why), 'aria-pressed': got ? String(got.includes(x.key)) : now !== undefined && String(x.key === now), disabled: !!why, 'data-key': x.key, style: tint(x.key), onclick: () => got ? flip(x.key) : on(x.key)}, h('span', {class: 'tile r' + x.rarity}, picture('characters', twinKey(x.key)) || h('b', {class: 'letter'}, x.name[0]), icon(x.element, 'corner'), fav(x.key) && icon('heart', 'liked')), h('span', {}, x.name)); };
  const places = got && h('div', {class: 'row places'}), flip = k => { if (got.includes(k)) got.splice(got.indexOf(k), 1); else if (got.length < SLOTS) got.push(k); fill(); box.querySelector(`[data-key="${k}"]`)?.focus({preventScroll: true}); };
  const fill = () => {
    places?.replaceChildren(...range(1, SLOTS, n => n).map(([n]) => { const k = got[n - 1]; return k ? h('button', {type: 'button', class: 'place', title: T('Remove {0}', character(k).name), 'aria-label': T('Remove {0}', character(k).name), onclick: () => flip(k)}, face(k), icon('close')) : h('span', {class: 'place dim'}, n); }), h('button', {id: 'done', type: 'button', class: 'main', disabled: !got.length, onclick: () => { shut(); on(got); }}, icon('check'), T('Done')));
    const some = all.filter(x => called(x, v.q) && (!v.el.size || v.el.has(x.element)) && (!v.kind.size || v.kind.has(x.weapon)) && (!v.star.size || v.star.has(x.rarity))), own = some.filter(x => mineCharacter(x.key)).sort((a, b) => fav(b.key) - fav(a.key)), rest = some.filter(x => !mineCharacter(x.key));
    const part = (name, v) => v.length > 0 && [name && h('h3', {class: 'dim'}, name, ' · ', v.length), h('div', {class: 'squares'}, v.map(one))];
    box.replaceChildren(...[...mineFirst ? [part(own.length && T('Mine'), own), part(own.length && T('Others'), rest)] : [part('', rest), part(T('Already yours'), own)], !some.length && empty(T('Nothing found.'))].flat().filter(Boolean));
  };
  fill();
  dialog(dialogHead(title), note && empty(note), h('div', {class: 'list-bar'}, searchField(T('Search characters'), '', q => { v.q = q; fill(); }), elementToggles(v.el, fill), classToggles(v.kind, fill), starToggles([5, 4], v.star, fill)), box, got && h('div', {class: 'foot'}, places));
  $('dialog')?.classList.add('wide-dialog');
}
const addCharacter = () => characterGrid(T('Add character'), {on: k => { if (!mineCharacter(k)) putMine(m => m.characters.push(newCharacter(k)), () => { behind = true; }); go(characterHref(k)); }});

// ---------------------------------------------------------------------------------------------
// Weapons

/** A weapon's own stats at its level: [[stat by its GOOD name, value]]. */
function armStats(x) {
  const s = ARM_STATS[low(x.key)], l = Math.max(1, Math.min(90, x.level)) - 1;
  if (!s) return [];
  const step = x.ascension ?? CAPS.findIndex(c => c >= x.level);
  return [['atk', s[0] * ARM_CURVES[s[1]][l] + ARM_STEPS[s[2]][Math.max(0, Math.min(step, ARM_STEPS[s[2]].length - 1))]], ...s[3] ? [[s[3], s[4] * ARM_CURVES[s[5]][l] * (s[3] === 'eleMas' ? 1 : 100)]] : []];
}
/** A value the way the game writes it: 46.6% or 4,780. */
const figure = (k, v) => k.endsWith('_') ? point(v.toFixed(1)) + (lang === 'ru' ? '\u00a0%' : '%') : int(v);
const statLine = (k, v, cls, ...more) => h('span', {class: 'stat ' + (cls || ''), title: stat(GOOD_STAT[k])?.replace(/%$/, '')}, statIcon(GOOD_STAT[k]), figure(k, v), more);
/** `plain` is a weapon that is nobody's copy: no level or refinement on the picture, `mark` may stand in their place;
    `nameless` leaves the name out where the heading has it. */
const armFace = (x, plain, mark, nameless) => h('div', {class: 'gear-face arm-face'}, h('div', {class: `pic r${arms[low(x.key)]?.rarity || 1}`}, picture('weapons', low(x.key)), !plain && [h('span', {class: 'chip-level'}, levelOf(x).join('/')), (arms[low(x.key)]?.rarity || 3) > 2 && h('span', {class: 'chip-refine'}, 'R' + x.refinement)], mark),
  h('div', {class: 'arm-text'}, !nameless && h('b', {}, weapon(low(x.key)).name), arms[low(x.key)] && h('span', {class: 'dim small'}, icon(arms[low(x.key)].class), T(KIND[arms[low(x.key)].class])), h('div', {class: 'row'}, armStats(x).map(([k, v]) => statLine(k, v)))));
const KIND = {sword: 'Sword', claymore: 'Claymore', polearm: 'Polearm', bow: 'Bow', catalyst: 'Catalyst'};
const armView = {all: null, order: 'age', q: '', kind: new Set(), star: new Set(), worn: new Set(), lock: new Set(), sort: 'level', up: false, open: false};

/** A weapon as it is in the game: at the highest level, not anybody's copy. */
const gameArm = k => { const top = arms[k].rarity > 2; return {key: k, level: top ? 90 : 70, ascension: top ? 6 : 4, refinement: 1}; };
const armCopies = k => mine.weapons.map((x, i) => i).filter(i => low(mine.weapons[i].key) === k);
/** Teams of the Base whose best build has this weapon, with who holds it. */
const armTeams = k => baseTeams.map(s => ({s, holders: (peak(s).gear || []).filter(x => x.weapon === k).map(x => x.key)})).filter(x => x.holders.length).sort((a, b) => peak(b.s).mean - peak(a.s).mean);
/** "Mine" and "All" above a list; `all` is what is shown now. */
const whichSwitch = (v, all) => h('div', {class: 'seg', role: 'group', 'aria-label': T('Show')}, [[T('Mine'), false], [T('All'), true]].map(([n, a]) => h('button', {type: 'button', 'aria-pressed': String(all === a), onclick: () => { v.all = a; route(); }}, n)));

/** Everything about one weapon: the own copies, each changed right here, and who plays it in the Base. */
function weaponWindow(k) {
  const a = arms[k], about = 'weapon:' + k, open = $('dialog')?.open && $('dialog').about === about, focus = open && document.activeElement?.dataset.f, top = open ? $('dialog').scrollTop : 0;
  const done = () => { if ($('dialog')?.open) { behind = true; if ($('dialog').about === about) weaponWindow(k); } else route(); };
  const add = () => putMine(m => m.weapons.push(newArm(k)), done);
  const copy = i => {
    const x = {...mine.weapons[i]}, keep = () => putMine(m => { m.weapons[i] = x; }, done);
    return h('article', {class: 'gear-card arm-copy'}, armFace(x), lockButton('weapons', i, done),
      h('div', {class: 'stack arm-set'}, levelField(x, a.rarity > 2 ? 90 : 70, keep), a.rarity > 2 && steps(T('Refinement'), range(1, 5, n => 'R' + n), x.refinement, n => { x.refinement = n; keep(); }, `r${i}-`)),
      h('div', {class: 'gear-bar'}, wearerButton('weapons', i, done), deleteButton('weapons', i, a.name, done)));
  };
  const copies = armCopies(k), teams = armTeams(k);
  dialog(h('div', {class: 'dialog-head'}, h('div', {class: 'row'}, h('h2', {class: 'row'}, icon(a.class), a.name), stars(a.rarity)), tool('close', T('Close'), shut)),
    h('div', {class: 'stack'},
      h('div', {class: 'gear-card arm-about'}, armFace(gameArm(k), true, null, true), h('p', {class: 'dim small'}, T('At level {0}.', gameArm(k).level)), passive({key: k})),
      h('div', {class: 'row spread'}, h('h3', {}, T('Your copies'), h('span', {class: 'dim num'}, ' ' + copies.length)), act('plus', T('Add to inventory'), add)),
      copies.length ? h('div', {class: 'gear-six'}, copies.map(copy)) : empty(T('You do not have this weapon. The Base and your teams can use it all the same.')),
      h('h3', {title: T('Only the best build of every team is looked at.')}, T('In the best builds of the Base'), h('span', {class: 'dim num'}, ' ' + teams.length)),
      teams.length ? h('div', {class: 'team-lines'}, teams.map(({s, holders}) => h('a', {class: 'team-line', href: '#base/' + s.id + '/' + teamKey(holders[0])}, h('span', {class: 'faces'}, s.characters.map(y => face(y, 'round'))), h('span', {class: 'cut'}, holders.map(y => character(y).name).join(', ')), h('b', {class: 'num'}, int(peak(s).mean))))) : empty(T('No team of the Base has it in its best build.'))));
  Object.assign($('dialog'), {about, scrollTop: top}).classList.add('wide-dialog');
  if (focus) $('dialog').querySelector(`[data-f="${focus}"]`)?.focus();
}

/** Every weapon of the game. */
function catalogArms(head) {
  const v = armView, box = h('div', {class: 'cards'}), all = Object.values(arms), atk = x => armStats(gameArm(x.key))[0]?.[1] || 0;
  const by = {age: (a, b) => -newer(a.key, b.key), star: (a, b) => a.rarity - b.rarity, atk: (a, b) => atk(a) - atk(b)};
  const order = {get sort() { return v.order; }, set sort(x) { v.order = x; }, get up() { return v.up; }, set up(x) { v.up = x; }};
  const card = x => { const n = armCopies(x.key).length; return h('article', {class: 'gear-card' + (n ? '' : ' far')}, h('a', {class: 'cover', href: weaponHref(x.key) + listHref('weapons').slice('#weapons'.length), 'aria-label': x.name}), armFace(gameArm(x.key), true, n > 0 && h('span', {class: 'chip-refine'}, T('Yours: {0}', n)))); };
  const reset = () => { Object.assign(v, {q: '', kind: new Set(), star: new Set()}); route(); };
  const fill = () => {
    const list = all.filter(x => called(x, v.q) && (!v.kind.size || v.kind.has(x.class)) && (!v.star.size || v.star.has(x.rarity))).sort((a, b) => (v.up ? 1 : -1) * by[v.order](a, b) || newer(a.key, b.key));
    bar.count(list.length, all.length);
    keepList();
    if (list.length) grow(box, list, card); else box.replaceChildren(nothing(reset));
  };
  const bar = listBar([whichSwitch(v, true), searchField(T('Search weapons'), v.q, q => { v.q = q; fill(); }), classToggles(v.kind, fill), starToggles([5, 4, 3, 2, 1], v.star, fill)], sorter([['age', T('Release')], ['star', T('Rarity')], ['atk', T('Base ATK')]], order, fill), reset);
  fill();
  return [inventoryTabs('weapons'), head(all.length), bar.row, box];
}

function pageArms() {
  const v = armView, n = mine.weapons.length, box = h('div', {class: 'cards'}), add = () => armGrid(T('Add weapon'), {on: k => { shut(); putMine(m => m.weapons.push(newArm(k)), () => mine.weapons.length > 1 ? fill() : route()); editArm(mine.weapons.length - 1, fill); }});
  const title = count => pageHead(T('Weapons'), count, fileButtons(), act('plus', T('Add weapon'), add, 'main'));
  if (v.all ?? !n) return catalogArms(title);
  let shown = [];
  if (!n) return [inventoryTabs('weapons'), title(0), h('div', {class: 'row'}, whichSwitch(v, false)), blank('blade', T('No weapons yet'), T('Import your inventory from a GOOD file or add weapons by hand.'), act('upload', T('Import'), importMine, 'main'), act('plus', T('Add weapon'), add))];
  const of = x => arms[low(x.key)] || {name: x.key, rarity: 1, en: x.key};
  const card = i => { const x = mine.weapons[i]; return h('article', {class: 'gear-card'}, arms[low(x.key)] ? h('a', {class: 'cover', href: weaponHref(low(x.key)) + listHref('weapons').slice('#weapons'.length), 'aria-label': of(x).name}) : h('button', {type: 'button', class: 'cover', 'aria-label': T('{0}: level and refinement', of(x).name), onclick: () => editArm(i, fill)}), armFace(x), lockButton('weapons', i, fill), h('div', {class: 'gear-bar'}, wearerButton('weapons', i, fill), deleteButton('weapons', i, of(x).name, fill))); };
  const by = {level: (a, b) => a.level - b.level || of(a).rarity - of(b).rarity, star: (a, b) => of(a).rarity - of(b).rarity || a.level - b.level, refine: (a, b) => a.refinement - b.refinement || of(a).rarity - of(b).rarity, atk: (a, b) => (armStats(a)[0]?.[1] || 0) - (armStats(b)[0]?.[1] || 0), age: (a, b) => -newer(low(a.key), low(b.key))};
  const reset = () => { Object.assign(v, {q: '', kind: new Set(), star: new Set(), worn: new Set(), lock: new Set()}); route(); };
  const groups = {}, fits = (x, skip) => called({name: '', ru: '', en: '', ...of(x)}, v.q) && (skip === 'kind' || !v.kind.size || v.kind.has(of(x).class)) && (skip === 'star' || !v.star.size || v.star.has(of(x).rarity)) && (!v.worn.size || v.worn.has(!!x.location)) && (!v.lock.size || v.lock.has(!!x.lock));
  const fill = () => {
    if (!mine.weapons.length) return route();
    const list = mine.weapons.map((x, i) => i).filter(i => fits(mine.weapons[i])).sort((a, b) => (v.up ? 1 : -1) * by[v.sort](mine.weapons[a], mine.weapons[b]) || newer(low(mine.weapons[a].key), low(mine.weapons[b].key)));
    shown = list;
    head.querySelector('h1 .num').textContent = int(mine.weapons.length);
    bar.count(list.length, mine.weapons.length);
    keepList();
    if (list.length) grow(box, list, card); else box.replaceChildren(nothing(reset));
    filters.count([v.star, v.worn, v.lock].filter(s => s.size).length);
    tallies();
  };
  const tallies = () => { for (const [k, f] of [['kind', x => of(x).class], ['star', x => of(x).rarity]]) if (groups[k]) tally(groups[k], mine.weapons.filter(x => fits(x, k)), x => [f(x)]); };
  const filters = filterPanel(v, () => [h('div', {class: 'filter'}, h('h3', {}, T('Rarity')), groups.star = starToggles([5, 4, 3, 2, 1], v.star, fill)), h('div', {class: 'filter'}, h('h3', {}, T('Inventory')), usedToggles('weapons', v, fill))], () => tallies());
  const bar = listBar([whichSwitch(v, false), searchField(T('Search weapons'), v.q, q => { v.q = q; fill(); }), groups.kind = classToggles(v.kind, fill), filters.button], sorter([['level', T('Level')], ['star', T('Rarity')], ['refine', T('Refinement')], ['atk', T('Base ATK')], ['age', T('Release')]], v, fill), reset, bulkButton('weapons', () => shown, fill));
  const head = title(n);
  fill();
  return [inventoryTabs('weapons'), head, bar.row, filters.panel, box];
}
const goodKey = en => en.replace(/[^A-Za-z0-9 -]/g, '').split(/[ -]/).map(w => w && w[0].toUpperCase() + w.slice(1)).join('');
/** Locked or not, worn or not, with how many there are of each. */
const usedToggles = (part, v, fill) => { const n = f => h('span', {class: 'dim num'}, int(mine[part].filter(f).length)); return [
  toggles([[true, [icon('lock'), T('Locked'), n(x => x.lock)], T('Locked')], [false, [icon('unlock'), T('Unlocked'), n(x => !x.lock)], T('Unlocked')]], v.lock, fill, T('Lock')),
  toggles([[false, [icon('bag'), T('Not equipped'), n(x => !x.location)], T('Not equipped')], [true, [icon('user'), T('Equipped'), n(x => x.location)], T('Equipped')]], v.worn, fill, T('Equipped'))]; };
/** The rest of the filters, folded under a button that tells how many are on. */
function filterPanel(v, make, opened) {
  const n = h('span', {class: 'on-count', hidden: true}), panel = h('section', {class: 'card filters', hidden: !v.open});
  const button = h('button', {type: 'button', 'aria-expanded': String(v.open), onclick: () => { v.open = !v.open; draw(); }}, icon('tune'), T('Filters'), n);
  const draw = () => { button.setAttribute('aria-expanded', String(v.open)); panel.hidden = !v.open; if (v.open && !panel.childNodes.length) { panel.append(...make().flat().filter(Boolean)); if (ready) opened(); } };
  let ready = false;
  draw();
  ready = true;
  return {button, panel, count: k => { n.textContent = k; n.hidden = !k; }};
}
const newArm = k => ({key: goodKey(arms[k].en), level: 90, ascension: 6, refinement: 1, location: '', lock: false});
/** `team` is the key of the character in the open team whose weapon is chosen. */
function armGrid(title, {cls, on, list, now, back, team: member}) {
  const v = {q: '', kind: new Set(cls ? [cls] : []), star: new Set()}, box = h('div', {class: 'options arms'}), all = (list || Object.values(arms)).sort((a, b) => b.rarity - a.rarity || newer(a.key, b.key));
  // ATK and the second stat of a weapon at its highest level
  const numbers = (x, kind) => h('span', {class: 'row small dim arm-numbers'}, kind && h('span', {title: T(KIND[x.class])}, icon(x.class)), armStats(gameArm(x.key)).map(([k, v]) => statLine(k, v)));
  let gains = null, found = [];
  const fill = () => {
    const some = all.filter(x => called(x, v.q) && (!v.kind.size || v.kind.has(x.class)) && (v.star.size ? v.star.has(x.rarity) : x.rarity > 2 || v.q)), worth = x => String(x.key === now) === 'true' ? 0 : gains.get(x.key) ?? GAIN_LOST - 1;
    if (gains) some.sort((a, b) => worth(b) - worth(a));
    found = some;
    box.replaceChildren(...some.map(x => h('button', {type: 'button', class: 'option', 'aria-pressed': now !== undefined && String(x.key === now), onclick: () => on(x.key)}, h('span', {class: 'tile r' + x.rarity}, picture('weapons', x.key)), h('span', {class: 'arm-name'}, h('b', {}, x.name), numbers(x, !cls)), gains?.has(x.key) && gainMark(gains.get(x.key)))));
    if (!some.length) box.append(empty(T('Nothing found.')));
  };
  fill();
  const byDamage = member && damageOrder(member, box, () => found.map(x => x.key).filter(k => k !== now), (x, k) => Object.assign(x, {weapon: k, refine: pick[k].refine, params: clone(pick[k].params), arm: undefined}), got => { gains = got; fill(); });
  dialog(dialogHead(title), h('div', {class: 'list-bar'}, searchField(T('Search weapons'), '', q => { v.q = q; fill(); }), !cls && classToggles(v.kind, fill), starToggles([5, 4, 3], v.star, fill), byDamage), box);
  $('dialog').classList.add('wide-dialog');
  $('dialog').back = back;
}
const LEVELS = [[1, 0], [20, 0], [20, 1], [40, 1], [40, 2], [50, 2], [50, 3], [60, 3], [60, 4], [70, 4], [70, 5], [80, 5], [80, 6], [90, 6]];
/** The passive's text belongs to the game, so the page only leads to it. */
const passive = x => arms[low(x.key)] && h('a', {class: 'dim small link', href: `https://gi.yatta.moe/${lang}/archive/weapon/${arms[low(x.key)].id}`, target: '_blank', rel: 'noreferrer'}, T('What the passive does: gi.yatta.moe'));
/** The level and refinement of the weapon number `i`; `back` opens what was there before. */
function editArm(i, done, back) {
  const x = structuredClone(mine.weapons[i]), a = arms[low(x.key)], box = h('div', {class: 'gear-card'}), draw = () => box.replaceChildren(armFace(x)), end = f => { if (back) back(); else shut(); putMine(...f); };
  draw();
  const bin = act('bin', T('Delete'), () => end([m => m.weapons.splice(i, 1), done, T('Deleted: {0}', a?.name || x.key)]), 'risky');
  bin.disabled = !!x.lock;
  dialog(dialogHead(a?.name || x.key), box, levelField(x, (a?.rarity || 5) > 2 ? 90 : 70, draw), steps(T('Refinement'), range(1, 5, n => 'R' + n), x.refinement, n => { x.refinement = n; draw(); }),
    passive(x),
    h('div', {class: 'row spread foot'}, bin, h('button', {type: 'button', class: 'main', onclick: () => end([m => { m.weapons[i] = x; }, done])}, T('Save'))));
  $('dialog').classList.add('slim');
  $('dialog').back = back;
}

// ---------------------------------------------------------------------------------------------
// Artifacts

const setPicture = x => picture('sets', `${low(x.setKey)}_${x.slotKey}`) || icon(x.slotKey);
// The best single roll of a five-star piece; a roll is 70, 80, 90 or 100 percent of it
const ROLL = {hp: 298.75, atk: 19.45, def: 23.15, hp_: 5.83, atk_: 5.83, def_: 7.29, eleMas: 23.31, enerRech_: 6.48, critRate_: 3.89, critDMG_: 7.77};
const rollOf = (k, rarity) => ROLL[k] * (['hp', 'atk', 'def'].includes(k) ? [.1, .24, .48, .8, 1] : [.25, .4, .6, .8, 1])[rarity - 1];
/** How each substat was rolled: {key, value, sum, rolls}. The sum is in best rolls; how it splits is restored from the level where the value allows several ways. */
function rollsOf(x) {
  const v = x.substats.filter(s => s.key && s.value && ROLL[s.key]).map(s => { const sum = s.value / rollOf(s.key, x.rarity), t = Math.round(sum * 10); return {...s, sum, t, n: Math.max(1, Math.ceil(t / 10 - .05)), most: Math.max(1, Math.min(1 + Math.floor(x.level / 4), Math.floor(t / 7 + .05)))}; });
  // a piece starts with one line fewer than it can hold, or with all, and gains a roll every four levels
  let less = Math.max(0, x.rarity - 2) + Math.floor(x.level / 4) - v.reduce((a, s) => a + s.n, 0);
  for (const s of v) { const add = Math.max(0, Math.min(less, s.most - s.n)); s.n += add; less -= add; }
  for (const s of v) { let left = Math.max(7 * s.n, Math.min(10 * s.n, s.t)); s.rolls = Array.from({length: s.n}, (_, i) => { const r = Math.ceil(left / (s.n - i)); left -= r; return r; }).sort((a, b) => a - b); s.sum = s.rolls.reduce((a, b) => a + b) / 10; }
  return v;
}
// What the editor accepts. A substat is a whole number of tenths of its best roll: 7 to 10 in one roll, 14 to 20 in two, anything from 21 on
const tenths = (s, rarity) => Math.round(s.value / rollOf(s.key, rarity) * 10);
const valueOf = (k, rarity, t) => +(rollOf(k, rarity) * t / 10).toFixed(k.endsWith('_') ? 1 : 0);
const sumFits = (t, rarity) => t > 6 && (t < 11 || t > 13) && t <= 10 * (rarity + 1);
/** Our rolls are rounded, so a long sum may differ from the game by the last digit. One and two stars roll differently and are not checked. */
const possible = (s, rarity) => { const t = tenths(s, rarity); return rarity < 3 || sumFits(t, rarity) && Math.abs(rollOf(s.key, rarity) * t / 10 - s.value) < (s.key.endsWith('_') ? .09 : .6); };
/** The possible values on both sides of an impossible one. */
const nearest = (s, rarity) => { const v = Array.from({length: 10 * (rarity + 1) + 1}, (_, t) => t).filter(t => sumFits(t, rarity)).map(t => valueOf(s.key, rarity, t)); return [v.filter(y => y < s.value).at(-1), v.find(y => y > s.value)].filter(y => y !== undefined); };
/** The fewest rolls a line can consist of, or the most. */
const leastRolls = (s, rarity, most) => !s.key || !s.value ? 0 : Math.max(1, most ? Math.floor(tenths(s, rarity) / 7) : Math.ceil(tenths(s, rarity) / 10));
const rollCount = (x, most) => x.substats.reduce((a, s) => a + leastRolls(s, x.rarity, most), 0);
/** The lowest level with this many rolls: a piece starts with up to `rarity - 1` lines and gains a roll every four levels. */
const leastLevel = x => 4 * Math.max(0, rollCount(x) - Math.max(0, x.rarity - 1), ...x.substats.map(s => leastRolls(s, x.rarity) - 1));
/** A number as typed from the game, where the comma is a decimal point in some languages and splits thousands in others. */
const typed = (k, text) => {
  let t = text.replace(/[\s%+]/g, '');
  if (!k.endsWith('_')) t = t.replace(/[.,](?=\d{3}$)/, '');
  return t === '' ? 0 : /^\d*[.,]?\d*$/.test(t) && /\d/.test(t) ? +(+t.replace(',', '.')).toFixed(k.endsWith('_') ? 1 : 0) : NaN;
};
const worth = (x, count) => rollsOf(x).reduce((a, s) => a + (!count || count.has(s.key) ? s.sum : 0), 0);
const tone = n => 'q' + Math.max(1, Math.min(6, Math.floor(n)));
const percent = n => Math.round(n * 100) + '%';
/** The piece itself: the picture with its level and main stat, and the substats with a bar for every roll. */
function pieceFace(x, count) {
  const k = x.mainStatKey;
  return h('div', {class: 'gear-face'}, h('div', {class: 'pic r' + x.rarity}, setPicture(x), h('span', {class: 'chip-level ' + tone(1 + x.level / 4)}, '+' + x.level), h('span', {class: 'chip-main', title: stat(GOOD_STAT[k])}, statIcon(GOOD_STAT[k]), figure(k, mainValue(x)))),
    h('div', {class: 'subs4'}, rollsOf(x).map(s => statLine(s.key, s.value, tone(s.rolls.length) + (count && count.size && !count.has(s.key) ? ' off' : ''), h('span', {class: 'bars', title: T('Rolls: {0}', s.rolls.map(r => r * 10 + '%').join(' + '))}, s.rolls.map(r => h('i', {class: 'b' + r}))), h('small', {class: 'dim'}, percent(s.sum))))));
}
const SUBS = Object.keys(ROLL);
const sift = {set: '', slot: new Set(), main: new Set(), sub: new Set(), star: new Set(), lock: new Set(), worn: new Set(), count: new Set(), who: '', from: 0, to: 20, sort: 'crit', up: false, open: false};
function pageArtifacts() {
  const v = sift, n = mine.artifacts.length;
  const first = () => editPiece(null, {done: route});
  if (!n) return [inventoryTabs('artifacts'), pageHead(T('Artifacts'), 0, fileButtons(), act('plus', T('Add artifact'), first, 'main')), blank('flower', T('No artifacts yet'), T('Import a GOOD file with your inventory. Teams use standard artifacts until then.'), act('upload', T('Import'), importMine, 'main'), act('plus', T('Add artifact'), first))];
  const box = h('div', {class: 'cards'}), label = k => suits[low(k)]?.name || k;
  let shown = [], twins = v.twins && duplicates(mine.artifacts);
  const edit = i => editPiece(i, {done: fill}), add = () => editPiece(null, {done: fill});
  const card = i => pieceCard(i, {count: v.count, done: fill, open: {name: T('{0}: edit', label(mine.artifacts[i].setKey)), on: () => edit(i)}, more: h('div', {class: 'gear-bar'}, wearerButton('artifacts', i, fill), deleteButton('artifacts', i, label(mine.artifacts[i].setKey), fill))});
  const by = {crit: (a, b) => critOf(a) - critOf(b), worth: (a, b) => worth(a, v.count.size ? v.count : null) - worth(b, v.count.size ? v.count : null), level: (a, b) => a.level - b.level, star: (a, b) => a.rarity - b.rarity || a.level - b.level, set: (a, b) => -newer(low(a.setKey), low(b.setKey))};
  const reset = () => { Object.assign(v, {set: '', slot: new Set(), main: new Set(), sub: new Set(), star: new Set(), lock: new Set(), worn: new Set(), count: new Set(), who: '', from: 0, to: 20, twins: false}); route(); };
  const wornBySomeone = () => {
    const shown = h('span'), look = () => shown.replaceChildren(...v.who ? [face(v.who, 'round'), h('span', {class: 'cut'}, character(v.who).name)] : [icon('people'), h('span', {class: 'dim'}, T('anyone'))]);
    look();
    return h('div', {class: 'field'}, h('span', {class: 'dim'}, T('Who wears it')), tileButton(T('Who wears it'), shown, () => ({search: T('Name'), list: [{key: '', face: iconTile(icon('people')), text: T('anyone'), now: !v.who}, ...some(x => x.location && whose(x), k => character(k).name).map(([k]) => ({...characterOption(k), now: k === v.who}))], on: k => { v.who = k; look(); fill(); }})));
  };
  const groups = {}, fits = (x, skip) => (!v.set || low(x.setKey) === v.set) && (skip === 'slot' || !v.slot.size || v.slot.has(x.slotKey)) && (skip === 'main' || !v.main.size || v.main.has(x.mainStatKey)) && [...v.sub].every(k => x.substats.some(s => s.key === k)) && (skip === 'star' || !v.star.size || v.star.has(x.rarity)) && (!v.lock.size || v.lock.has(!!x.lock)) && (!v.worn.size || v.worn.has(!!x.location)) && (!v.who || x.location && whose(x) === v.who) && x.level >= v.from && x.level <= v.to;
  const fill = () => {
    const all = mine.artifacts;
    if (!all.length) return route();
    head.querySelector('h1 .num').textContent = int(all.length);
    if (v.twins) twins = duplicates(all);
    const list = all.map((x, i) => i).filter(i => fits(all[i]) && (!v.twins || twins.has(i))), f = by[v.sort];
    // the keys are counted once each: an inventory holds thousands
    const slow = v.sort === 'worth' && new Map(list.map(i => [i, worth(all[i], v.count.size ? v.count : null)]));
    list.sort((a, b) => (v.up ? 1 : -1) * (slow ? slow.get(a) - slow.get(b) : f(all[a], all[b])) || critOf(all[b]) - critOf(all[a]) || a - b);
    if (v.twins) list.sort((a, b) => twins.get(a) - twins.get(b) || all[b].level - all[a].level);
    shown = list;
    bar.count(list.length, all.length);
    keepList();
    if (list.length) grow(box, list, card); else box.replaceChildren(nothing(reset));
    filters.count([v.main, v.sub, v.star, v.lock, v.worn, v.count].filter(s => s.size).length + !!v.who + (v.from > 0 || v.to < 20));
    tallies();
  };
  const tallies = () => { for (const [k, f] of [['slot', x => [x.slotKey]], ['main', x => [x.mainStatKey]], ['star', x => [x.rarity]], ['sub', x => x.substats.map(s => s.key)]]) if (groups[k]) tally(groups[k], mine.artifacts.filter(x => fits(x, k)), f); };
  const some = (f, name) => [...new Set(mine.artifacts.map(f))].filter(Boolean).map(k => [k, name(k)]).sort((a, b) => newer(a[0], b[0]));
  const chip = k => [k, [statIcon(GOOD_STAT[k]), stat(GOOD_STAT[k]) || k], stat(GOOD_STAT[k]) || k], order = Object.keys(GOOD_STAT);
  const levels = () => { const one = (key, name) => h('input', {type: 'number', min: 0, max: 20, value: v[key], 'aria-label': name, onchange: e => { v[key] = Math.max(0, Math.min(20, Math.round(+e.target.value) || 0)); e.target.value = v[key]; fill(); }}); return h('div', {class: 'row'}, h('span', {class: 'dim'}, T('Level')), one('from', T('Lowest level')), '–', one('to', T('Highest level'))); };
  const filters = filterPanel(v, () => [
    h('div', {class: 'filter'}, h('h3', {}, T('Artifact')), h('div', {class: 'row'}, levels(), groups.star = starToggles([5, 4, 3], v.star, fill)), h('h3', {}, T('Main stat')), groups.main = toggles(order.filter(k => mine.artifacts.some(x => x.mainStatKey === k)).map(chip), v.main, fill, T('Main stat'))),
    h('div', {class: 'filter'}, h('h3', {}, T('Inventory')), usedToggles('artifacts', v, fill), wornBySomeone()),
    h('div', {class: 'filter'}, h('h3', {}, T('Has all these substats')), groups.sub = toggles(SUBS.map(chip), v.sub, fill, T('Has all these substats'))),
    h('div', {class: 'filter'}, h('h3', {title: T('Roll value: the sum of all substat rolls, 100% is one best roll')}, T('Substats in the roll value')), toggles(SUBS.map(chip), v.count, fill, T('Substats in the roll value')))], () => tallies());
  const bar = listBar([suitPicker(v, () => mine.artifacts, fill), groups.slot = toggles(Object.entries(SLOT).map(([k, n]) => [k, icon(k), T(n)]), v.slot, fill, T('Slot')), filters.button], sorter([['crit', T('CRIT value')], ['worth', T('Roll value')], ['level', T('Level')], ['star', T('Rarity')], ['set', T('Set')]], v, fill), reset, bulkButton('artifacts', () => shown, fill));
  const pairs = act('twins', T('Duplicates'), () => { v.twins = !v.twins; if (v.twins && !duplicates(mine.artifacts).size) { v.twins = false; say(T('No duplicates found.')); } else route(); }, 'press');
  pairs.setAttribute('aria-pressed', String(!!v.twins));
  const head = pageHead(T('Artifacts'), n, fileButtons(), pairs, act('plus', T('Add artifact'), add, 'main'));
  fill();
  return [inventoryTabs('artifacts'), head, bar.row, v.twins && empty(T('Pieces that may be one and the same: a second scan, or the piece before it was leveled. They stand side by side.')), filters.panel, box];
}
