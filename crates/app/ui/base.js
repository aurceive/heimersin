'use strict';
// База ротаций (docs/pages.md): отряды, персонажи, страница отряда. Прежняя страница с редактором и поиском — /old.
// Теория и своё — отдельные куски: пара есть не у всякого, и их ещё будут переставлять.

const $ = id => document.getElementById(id);
/** Элемент: `h('p', {class: 'dim'}, 'текст', узел)`. Текст всегда вставляется как текст. */
function h(tag, attrs, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v === false || v == null) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'value') e.value = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  e.append(...kids.flat(9).filter(x => x != null && x !== false));
  return e;
}
const int = x => Math.round(x).toLocaleString('ru-RU');
const pct = x => (x * 100).toFixed(1).replace('.', ',').replace('-', '−') + '\u00a0%';
const many = (n, a, b, c) => `${n}\u00a0${n % 10 === 1 && n % 100 !== 11 ? a : n % 10 > 1 && n % 10 < 5 && (n % 100 < 10 || n % 100 > 20) ? b : c}`;

async function call(path, body) {
  let r;
  try {
    r = await fetch(path, body === undefined ? {} : {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body)});
  } catch {
    throw new Error('Сервер не отвечает. Запустите его командой heimersin и обновите страницу.');
  }
  const v = await r.json();
  if (!r.ok) throw new Error(v.error || 'Ошибка сервера');
  return v;
}
let tipTimer;
function say(text) {
  $('tip').textContent = text;
  $('tip').hidden = false;
  clearTimeout(tipTimer);
  tipTimer = setTimeout(() => { $('tip').hidden = true; }, 4500);
}
const guard = f => async (...a) => { try { return await f(...a); } catch (e) { say(e.message); } };

// ---------------------------------------------------------------------------------------------
// Данные

let meta, squads, own = [], loaded = {};
const inSquad = k => k.replace(/^(aether|lumine)(?=.)/, 'traveler');
const squadId = keys => keys.map(inSquad).sort().join('-');
const everyone = {}, pick = {};
const hero = k => everyone[inSquad(k)] || {key: k, name: k, element: ''};
/** Имя с близнецом: в снаряжении важно, кто это. */
const twin = k => (k.startsWith('lumine') ? ' (Люмин)' : k.startsWith('aether') ? ' (Итэр)' : '');
const weapon = k => pick[k] || {name: k, class: ''};
const setName = k => pick[k]?.name || k;
const team = keys => keys.map(k => hero(k).name).join(', ');
/** Число расчёта; ротация может и не играться: это тоже ответ. */
const plays = c => 2 * c.whole >= c.rolls;
const dps = c => !c ? '—' : plays(c) ? int(c.mean) : 'не играется';
const levelKey = l => Object.entries(l || {}).sort().map(([k, c]) => `${k}:${c}`).join(',');
const levelName = l => l ? l.split(',').map(x => { const [k, c] = x.split(':'); return `${hero(k).name} с${c} вместо с${hero(k).cons}`; }).join(', ') : 'Базовая линия';

async function squad(id) {
  return loaded[id] ||= await call('/api/squad?id=' + encodeURIComponent(id));
}
/** Лучшее число отряда в списке: базовая линия, если она посчитана. */
function peak(s) {
  const usual = s.best.filter(b => b.energy === 'usual');
  return usual.find(b => !levelKey(b.level)) || usual[0] || s.best[0];
}

// ---------------------------------------------------------------------------------------------
// Адрес: #раздел/номер/вкладка?r=ротация&e=энергия&l=уровень&m — своё

const at = () => { const [p, q] = decodeURIComponent(location.hash.slice(1)).split('?'); return {path: p.split('/'), q: new URLSearchParams(q || '')}; };
function link(path, q = {}) {
  const u = new URLSearchParams(at().q);
  for (const [k, v] of Object.entries(q)) { if (v == null || v === '' || v === false) u.delete(k); else u.set(k, v === true ? '1' : v); }
  const s = u.toString();
  return '#' + path + (s ? '?' + s : '');
}
const go = u => { location.hash = u.slice(1); };
const here = q => link(at().path.join('/'), q);
const mine = () => at().q.has('m');

// ---------------------------------------------------------------------------------------------
// Общие куски

const tile = k => h('span', {class: 'tile ' + hero(k).element, 'aria-hidden': 'true'}, hero(k).name.slice(0, 2));
const modeSwitch = () => h('div', {class: 'switch', role: 'group', 'aria-label': 'Чьи данные'},
  [['Теория', false], ['Моё', true]].map(([n, m]) => h('button', {'aria-pressed': String(mine() === m), onclick: () => go(here({m}))}, n)));
const kv = rows => h('dl', {class: 'kv'}, rows.map(([a, b]) => [h('dt', {}, a), h('dd', {}, b)]));
const empty = (...x) => h('p', {class: 'dim'}, ...x);

/** Круг цветом по героям. */
function circle(c) {
  return c.split(/([a-z_]\w*)/i).map(w => {
    const k = meta.alias[w] || w, e = everyone[inSquad(k)];
    return e && pick[k] ? h('span', {style: `color:var(--${e.element});font-weight:600`}, w) : w;
  });
}

const squadRow = (s, b) => h('a', {class: 'squad', href: link('squad/' + s.id, {h: null, q: null, l: levelKey(b.level)})},
  h('span', {class: 'tiles'}, s.heroes.map(tile)),
  h('span', {class: 'who'}, h('b', {}, team(s.heroes)), h('span', {class: 'dim small'}, many(s.rotations, 'ротация', 'ротации', 'ротаций'), s.heroes.length < 4 && ', неполный')),
  h('span', {class: 'dps'}, int(b.mean)));

// ---------------------------------------------------------------------------------------------
// Отряды

function pageSquads() {
  const {q} = at(), who = q.get('h');
  const fits = keys => (!who || keys.map(inSquad).includes(who));
  const found = text => { const w = text.toLowerCase().split(/[\s,]+/).filter(Boolean); return keys => w.every(x => keys.some(k => hero(k).name.toLowerCase().split(/[\s(]+/).some(n => n.startsWith(x)))); };
  const box = h('div', {class: 'page'});
  const input = h('input', {type: 'search', placeholder: 'Герои через пробел', 'aria-label': 'Фильтр по героям', oninput: () => draw()});
  const draw = () => {
    const ok = found(input.value);
    box.replaceChildren(...(mine() ? ownSquads(k => fits(k) && ok(k)) : theorySquads(k => fits(k) && ok(k))));
  };
  draw();
  return [
    h('div', {class: 'row spread'}, h('h1', {}, 'Отряды'), input, modeSwitch()),
    who && h('div', {class: 'row'}, h('b', {}, 'С героем: ' + hero(who).name), h('a', {class: 'btn', href: here({h: null})}, 'Показать все')),
    box,
  ];
}

function theorySquads(ok) {
  const list = squads.filter(s => ok(s.heroes)), full = s => s.heroes.length === 4;
  const base = list.filter(s => full(s) && !levelKey(peak(s).level)), other = list.filter(s => full(s) && levelKey(peak(s).level)), part = list.filter(s => !full(s));
  const group = (name, v, note) => v.length > 0 && [name && h('h2', {style: 'margin:20px 0 10px'}, name), h('div', {class: 'card list'}, v.map(s => squadRow(s, peak(s))).map((r, i) => { if (note) r.querySelector('.who').append(h('span', {class: 'dim small'}, '. ' + note(v[i]))); return r; }))];
  if (!list.length) return [empty('Отрядов с такими героями в базе ещё нет.')];
  return [group('', base), group('На других созвездиях', other, s => levelName(levelKey(peak(s).level))), group('Неполные', part)].flat().filter(Boolean);
}

function ownSquads(ok) {
  const list = own.filter(x => ok(x.heroes));
  return [
    list.length ? h('div', {class: 'card list'}, list.map(ownRow)) : empty('Здесь появятся ваши отряды. Возьмите ротацию из теории или соберите свой.'),
    h('div', {class: 'row', style: 'margin-top:16px'}, h('a', {class: 'btn main', href: '/old#new'}, 'Собрать отряд')),
  ];
}
const ownRow = x => h('a', {class: 'squad', href: '/old#' + encodeURIComponent(x.id)}, h('span', {class: 'tiles'}, x.heroes.map(tile)),
  h('span', {class: 'who'}, h('b', {}, x.name), h('span', {class: 'dim small'}, team(x.heroes))), h('span', {class: 'dps'}, x.rating ? int(x.rating.mean) : '—'));

// ---------------------------------------------------------------------------------------------
// Персонажи

function pageHeroes() {
  const has = {};
  for (const s of squads) for (const k of s.heroes) { const b = has[k] ||= {n: 0, best: 0}; b.n++; b.best = Math.max(b.best, peak(s).mean); }
  const card = x => h('a', {class: 'hero', href: link('squads', {h: x.key, m: null})}, tile(x.key), h('span', {}, h('b', {}, x.name), h('span', {class: 'dim'}, has[x.key] ? `${many(has[x.key].n, 'отряд', 'отряда', 'отрядов')}, до ${int(has[x.key].best)}` : 'отрядов нет')));
  const all = Object.values(everyone), box = h('div', {class: 'grid'}), more = h('button', {onclick: () => { every = !every; draw(); }});
  const input = h('input', {type: 'search', placeholder: 'Имя', 'aria-label': 'Найти героя', oninput: () => draw()});
  let every = false;
  const draw = () => {
    const w = input.value.trim().toLowerCase();
    const v = all.filter(x => (w ? x.name.toLowerCase().includes(w) : every || has[x.key])).sort((a, b) => (has[b.key]?.best || 0) - (has[a.key]?.best || 0) || a.name.localeCompare(b.name, 'ru'));
    box.replaceChildren(...v.map(card));
    more.textContent = every ? 'Только с отрядами' : `Показать всех, ещё ${all.filter(x => !has[x.key]).length}`;
    more.hidden = !!w;
  };
  draw();
  return [h('div', {class: 'row spread'}, h('h1', {}, 'Персонажи'), input), box, h('div', {}, more)];
}

// ---------------------------------------------------------------------------------------------
// Отряд

/** Что выбрано на странице отряда: условия, ротации по порядку, выбранная и её лучший расчёт. */
function view(d) {
  const {q} = at(), energy = q.get('e') === 'none' ? 'none' : 'usual';
  const now = d.calcs.filter(c => c.energy === energy);
  const levels = [...new Set(now.map(c => levelKey(c.level)))].sort((a, b) => a.length - b.length);
  const level = levels.includes(q.get('l') || '') ? q.get('l') || '' : levels[0] ?? '';
  const calcs = now.filter(c => levelKey(c.level) === level).sort((a, b) => b.mean - a.mean);
  const best = r => calcs.find(c => c.rotation === r.id);
  const rows = d.rotations.map(r => ({r, c: best(r)})).sort((a, b) => (b.c?.mean || 0) - (a.c?.mean || 0)).map((x, i) => ({...x, n: i + 1}));
  return {energy, levels, level, calcs, rows, cur: rows.find(x => x.r.id === q.get('r')) || rows[0]};
}

async function pageSquad(id, tab) {
  const s = squads.find(x => x.id === id);
  if (!s) return [h('h1', {}, 'Такого отряда нет'), h('a', {href: '#squads'}, 'Все отряды')];
  const title = h('h1', {}, team(s.heroes));
  if (mine()) return [title, h('div', {class: 'row'}, modeSwitch()), ...ownSquad(s)];
  const d = await squad(id), v = view(d);
  const tabs = [['', 'Отряд'], ...s.heroes.map(k => [k, hero(k).name]), ['calc', 'Расчёты']];
  const now = tabs.some(t => t[0] === tab) ? tab : '';
  const choose = (name, label, list, value) => h('label', {}, label, h('select', {onchange: e => go(here({[name]: e.target.value}))}, list.map(([k, n]) => h('option', {value: k, selected: k === value}, n))));
  return [
    title,
    h('div', {class: 'strip'}, modeSwitch(),
      choose('r', 'Ротация', v.rows.map(x => [x.r.id, `№${x.n}, ${x.r.author}`]), v.cur.r.id),
      choose('e', 'Энергия', [['', 'обычная'], ['none', 'без энергии']], v.energy === 'none' ? 'none' : ''),
      v.levels.length > 1 ? choose('l', 'Созвездия', v.levels.map(l => [l, levelName(l)]), v.level) : h('span', {class: 'note'}, levelName(v.level)),
      h('span', {class: 'big num end'}, dps(v.cur.c))),
    h('nav', {class: 'tabs', 'aria-label': 'Вкладки отряда'}, tabs.map(([k, n]) => h('a', {class: 'btn', href: link(`squad/${id}${k && '/' + k}`), 'aria-current': k === now && 'page'}, n))),
    ...(now === '' ? tabTeam(s, v) : now === 'calc' ? tabCalc(s, d, v) : tabHero(s, v, now)),
  ];
}

/** Снаряжение героя без статов. */
const gearKey = x => x.weapon + '|' + x.sets.map(p => p.key + p.count).sort().join();

// --- вкладка «Отряд»

function gear(x) {
  return [`${weapon(x.weapon).name}, R${x.refine}`, h('br'), h('span', {class: 'dim'}, x.sets.map(p => setName(p.key) + (p.count < 4 ? ` (${p.count})` : '')).join(' + ') || 'без сета')];
}
function tabTeam(s, v) {
  const c = v.cur.c;
  return [
    c && h('div', {class: 'grid'}, c.heroes.map(x => h('a', {class: 'hero', href: link(`squad/${s.id}/${inSquad(x.key)}`)}, tile(x.key), h('span', {}, h('b', {}, `${hero(x.key).name}${twin(x.key)}, с${x.cons}`), gear(x))))),
    h('section', {class: 'card list'}, h('div', {class: 'row spread', style: 'padding:14px 16px'}, h('h2', {}, 'Ротации'), h('span', {class: 'dim small'}, 'Лучшая сборка из посчитанных')), v.rows.map(x => rotation(x, v))),
  ];
}
function rotation(x, v) {
  const on = x === v.cur, more = h('div', {class: 'more', hidden: true});
  const head = h('button', {'aria-expanded': 'false', onclick: () => {
    more.hidden = !more.hidden;
    head.setAttribute('aria-expanded', String(!more.hidden));
    if (!more.childNodes.length) more.append(
      h('ol', {class: 'code'}, x.r.circles.map(c => h('li', {}, circle(c)))),
      h('div', {class: 'row'}, !on && h('a', {class: 'btn main', href: here({r: x.r.id})}, 'Выбрать эту'), x.c && h('button', {onclick: guard(() => take(x))}, 'Взять себе'), x.c && h('button', {onclick: guard(() => copyConfig(x))}, 'Скопировать конфиг'), h('span', {class: 'dim small'}, `Добавлена ${x.r.added.split('-').reverse().join('.')}`)));
  }}, h('span', {class: 'dps' + (x.c && !plays(x.c) ? ' no' : '')}, dps(x.c)), h('span', {class: 'by'}, x.r.author), h('span', {class: 'text'}, circle(x.r.circles.join('; '))), on && h('span', {class: 'mark'}, 'выбрана'));
  return h('div', {class: 'rot' + (on ? ' on' : '')}, head, more);
}
const model = x => ({heroes: x.c.heroes, circles: x.r.circles, dry: x.c.energy === 'none'});
async function take(x) {
  const {id} = await call('/api/save', {id: null, name: `${hero(x.r.order[0]).name}: из базы, №${x.n}`, model: model(x), rating: {mean: x.c.mean, se: x.c.se, lag: [0, 10]}});
  location.href = '/old#' + encodeURIComponent(id);
}
async function copyConfig(x) {
  const {text} = await call('/api/text', model(x));
  await navigator.clipboard.writeText(text);
  say('Конфиг скопирован.');
}

// --- вкладка героя

let every = true; // ростер: с лучшей ротацией или с выбранной
function tabHero(s, v, k) {
  const at = x => x.heroes.find(y => inSquad(y.key) === k), good = v.calcs.filter(plays), list = every ? good : good.filter(c => c.rotation === v.cur.r.id);
  const num = r => v.rows.find(x => x.r.id === r).n;
  // чем снаряжение остальных отличается от лучшей сборки
  const others = (c, first) => {
    const v = c.heroes.flatMap((x, i) => { const y = first.heroes[i]; return inSquad(x.key) === k ? [] : [x.weapon !== y.weapon && `${hero(x.key).name}: ${weapon(x.weapon).name}`, gearKey(x).split('|')[1] !== gearKey(y).split('|')[1] && `${hero(x.key).name}: ${x.sets.map(p => setName(p.key)).join(' + ')}`]; }).filter(Boolean);
    return v.length > 0 && h('span', {class: 'dim small', style: 'display:block'}, v.join(', '));
  };
  const table = (name, key, label) => {
    const best = new Map();
    for (const c of list) { const w = key(at(c)); if (!best.has(w)) best.set(w, c); }
    const rows = [...best.values()], first = rows[0];
    return h('section', {class: 'card'}, h('h2', {}, name), rows.length ? h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, rows.length > 1 ? `Посчитано ${rows.length}` : 'Замены ещё не считали'), h('th', {}, 'Ротация'), h('th', {}, 'К лучшему'), h('th', {}, 'DPS'))),
      h('tbody', {}, rows.map(c => h('tr', {}, h('td', {}, label(at(c)), others(c, first)), h('td', {class: 'dim'}, '№' + num(c.rotation)), h('td', {class: 'dim num'}, c === first ? '' : pct(c.mean / first.mean - 1)), h('td', {class: 'num'}, h('b', {}, int(c.mean))))))) : empty('Здесь ещё ничего не считали.'));
  };
  const cls = meta.heroes.find(x => inSquad(x.key) === k)?.class, rest = meta.unknown[cls] || 0;
  const now = list[0] && at(list[0]);
  const swaps = squads.filter(x => x.id !== s.id && !x.heroes.includes(k) && x.heroes.length === s.heroes.length && s.heroes.filter(y => y !== k).every(y => x.heroes.includes(y)));
  return [h('div', {class: 'row pick', role: 'group', 'aria-label': 'Ротация для ростера'}, [['С лучшей ротацией', true], ['С выбранной', false]].map(([n, e]) => h('button', {'aria-pressed': String(every === e), onclick: () => { every = e; route(); }}, n)), h('span', {class: 'dim small'}, 'После каждой замены статы отряда подобраны заново. Это лучшее из посчитанного, а не предел.')),
    h('div', {class: 'two'}, h('div', {style: 'display:grid;gap:16px'}, table('Оружие', x => x.weapon, x => `${weapon(x.weapon).name}, R${x.refine}`),
      rest > 0 && empty(`Ещё ${many(rest, 'оружие', 'оружия', 'оружий')} этого класса симулятор пока не умеет.`),
      table('Сеты', x => x.sets.map(p => p.key + p.count).join(), x => x.sets.map(p => setName(p.key) + (p.count < 4 ? ` (${p.count})` : '')).join(' + ') || 'без сета')),
    h('div', {style: 'display:grid;gap:16px'}, now && h('section', {class: 'card'}, h('h2', {}, 'Статы в лучшей сборке'), stats(now)),
      h('section', {class: 'card'}, h('h2', {}, 'Заменить героя'), swaps.length ? swaps.map(x => { const n = x.heroes.find(y => !s.heroes.includes(y)); return h('a', {class: 'hero', href: link(`squad/${x.id}/${n}`, {r: null, l: null})}, tile(n), h('span', {}, h('b', {}, hero(n).name), 'те же трое, ' + int(peak(x).mean))); }) : empty('Отрядов с теми же тремя героями ещё нет.'))))];
}
const STAT = {hp: 'HP', 'hp%': 'HP %', atk: 'АТК', 'atk%': 'АТК %', def: 'ЗАЩ', 'def%': 'ЗАЩ %', em: 'МС', er: 'ВЭ', cr: 'КШ', cd: 'КУ', heal: 'Лечение', 'pyro%': 'Пиро', 'hydro%': 'Гидро', 'cryo%': 'Крио', 'electro%': 'Электро', 'anemo%': 'Анемо', 'geo%': 'Гео', 'dendro%': 'Дендро', 'phys%': 'Физ. урон'};
const stats = x => kv([['Пески', STAT[x.sands]], ['Кубок', STAT[x.goblet]], ['Корона', STAT[x.circlet]], ['Свободные роллы', x.free.map((n, i) => n > 0 && `${STAT[meta.subs[i]]} +${n}`).filter(Boolean).join(', ')]]);

// --- вкладка «Расчёты»


/** Кнопка расчёта и его ход. Расчёт идёт дальше, если уйти на другую страницу. */
function countBox(s, d, v) {
  const run = () => {
    const {r} = v.cur, energy = v.energy, level = v.cur.c?.level || {};
    const known = () => d.calcs.filter(c => c.rotation === r.id && c.energy === energy && levelKey(c.level) === v.level);
    countAll(`${team(s.heroes)}, №${v.cur.n}`, () => engineAsk({plan: {known: known(), energy, level, most: 60}}), async job => {
      const c = await engineAsk({fit: {rotation: r, job, by: 'вы'}});
      await call('/api/calc', c);
      if (!d.calcs.some(x => x.id === c.id)) d.calcs.push(c);
      return c;
    });
  };
  const c = counting;
  return h('section', {class: 'card', id: 'count'}, h('h2', {}, 'Посчитать на этом компьютере'),
    c.on ? [h('div', {class: 'row spread'}, h('span', {}, `Идёт: ${c.title}`), h('span', {class: 'num'}, `${c.done} из ${c.all}`)), h('div', {class: 'bar', role: 'img', 'aria-label': `Готово ${c.done} из ${c.all}`}, h('i', {style: `width:${c.all ? c.done / c.all * 100 : 0}%`})), h('div', {class: 'row'}, h('button', {onclick: stopCount}, 'Остановить'), h('span', {class: 'dim small'}, 'Можно уйти на другую страницу, но не закрывать вкладку. Посчитанное уже в базе.'))]
      : [empty('Сначала замены по одной, потом сочетания лучших. Каждой сборке статы подбираются заново.'), h('div', {class: 'row'}, h('button', {class: 'main', disabled: !v.cur.c || !plays(v.cur.c), onclick: run}, 'Считать дальше'), c.done > 0 && h('span', {class: 'dim small'}, `В прошлый раз посчитано ${c.done}`))],
    c.error && h('p', {class: 'dim small'}, 'Последняя ошибка: ' + c.error));
}
function tabCalc(s, d, v) {
  const of = d.calcs.filter(c => c.rotation === v.cur.r.id && c.energy === v.energy && levelKey(c.level) === v.level), c = v.cur.c;
  const n = (k, f) => new Set(of.map(x => f(x.heroes.find(y => inSquad(y.key) === k)))).size;
  return [h('div', {class: 'two'},
    h('section', {class: 'card'}, h('h2', {}, `Ротация №${v.cur.n}: что посчитано`), h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, 'Герой'), h('th', {}, 'Оружия'), h('th', {}, 'Сетов'))), h('tbody', {}, s.heroes.map(k => h('tr', {}, h('td', {}, hero(k).name), h('td', {class: 'num'}, n(k, x => x.weapon)), h('td', {class: 'num'}, n(k, x => x.sets.map(p => p.key).join())))))),
      empty(`Всего сборок с этой ротацией: ${of.length}, из них сочетаний нескольких замен: ${of.filter(x => c && x.heroes.filter((y, i) => gearKey(y) !== gearKey(c.heroes[i])).length > 1).length}.`)),
    h('div', {style: 'display:grid;gap:16px'}, countBox(s, d, v), c && plays(c) && h('section', {class: 'card'}, h('h2', {}, 'Как посчитано число'), kv([['DPS', `${int(c.mean)} ± ${int(c.se)}`], ['Худший бой', int(c.min)], ['Все круги собрались', `${c.whole} из ${c.rolls}`], ['Задержка в конце', c.delay ? many(c.delay, 'кадр', 'кадра', 'кадров') : 'нет'], ['Симулятор', `${c.engine}, версия ${c.version}`], ['Посчитал', c.by]]), empty('Шесть кругов, случайная энергия и задержка 0–10 кадров перед каждым действием. После последнего действия бой длится столько, сколько выгодно, не дольше 10 с. Повтор даёт то же число.'))))];
}

// --- своё

function ownSquad(s) {
  const list = own.filter(x => squadId(x.heroes) === s.id);
  return [
    list.length ? h('div', {class: 'card list'}, list.map(ownRow)) : h('section', {class: 'card'}, h('h2', {}, 'Своего отряда с этими героями ещё нет'), empty('Возьмите ротацию из теории: она откроется в редакторе, где можно менять оружие, статы и текст.'), h('div', {class: 'row'}, h('button', {class: 'main', onclick: guard(async () => { const v = view(await squad(s.id)); if (v.rows[0].c) await take(v.rows[0]); else say('У этой ротации ещё нет расчёта.'); })}, 'Взять себе лучшую'))),
  ];
}

// ---------------------------------------------------------------------------------------------

let turn = 0;
async function route() {
  const {path} = at(), t = ++turn, page = path[0] || 'squads';
  const light = localStorage.getItem('theme') === 'light';
  document.documentElement.classList.toggle('light', light);
  document.body.classList.toggle('mine', mine() && page !== 'heroes');
  $('nav').replaceChildren(...[['squads', 'Отряды'], ['heroes', 'Персонажи']].map(([k, n]) => h('a', {class: 'btn', href: '#' + k, 'aria-current': (page === k || k === 'squads' && page === 'squad') && 'page'}, n)),
    ...counting.on ? [h('span', {class: 'busy small'}, `Считаю: ${counting.done} из ${counting.all}`)] : [],
    h('a', {class: 'btn end', href: '/old'}, 'Редактор и поиск'), h('button', {onclick: () => { localStorage.setItem('theme', light ? 'dark' : 'light'); route(); }}, light ? 'Тёмная тема' : 'Светлая тема'));
  let v;
  try {
    v = page === 'squad' ? await pageSquad(path[1], path[2] || '') : page === 'heroes' ? pageHeroes() : pageSquads();
  } catch (e) {
    v = [h('h1', {}, 'Не получилось'), h('p', {}, e.message)];
  }
  if (t !== turn) return;
  $('main').replaceChildren(...v.flat().filter(Boolean));
  document.title = ($('main').querySelector('h1')?.textContent || 'heimersin') + ' — heimersin';
}
// ход расчёта: на своей вкладке — весь, на остальных — строкой в меню
let drawn = 0;
onCount = end => {
  if (end) squads && call('/api/squads').then(v => { squads = v; route(); }).catch(() => {});
  else if (performance.now() - drawn > 400 || !counting.on) { drawn = performance.now(); route(); }
};
addEventListener('beforeunload', e => { if (counting.on) e.preventDefault(); });
addEventListener('hashchange', route);
(async () => {
  try {
    let v;
    [meta, squads, v] = await Promise.all([call('/api/meta'), call('/api/squads'), call('/api/variants')]);
    own = v.items.filter(x => x.mine);
    for (const x of meta.everyone) everyone[x.key] = x;
    for (const x of [...meta.heroes, ...meta.weapons, ...meta.sets]) pick[x.key] = x;
    await route();
  } catch (e) {
    $('main').replaceChildren(h('h1', {}, 'Не получилось'), h('p', {}, e.message));
  }
})();
