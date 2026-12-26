'use strict';
// База ротаций и свои отряды (docs/pages.md). Общее — раздел «База», своё — «Мои отряды», переключателя между ними нет.
// Прежняя страница с редактором и поиском — /old.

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
// Адрес: #squads, #squad/отряд/вкладка?r=ротация&e=энергия&l=уровень, #heroes, #own, #own/отряд/вариант

const at = () => { const [p, q] = decodeURIComponent(location.hash.slice(1)).split('?'); return {path: p.split('/'), q: new URLSearchParams(q || '')}; };
function link(path, q = {}) {
  const u = new URLSearchParams(at().q);
  for (const [k, v] of Object.entries(q)) { if (v == null || v === '' || v === false) u.delete(k); else u.set(k, v === true ? '1' : v); }
  const s = u.toString();
  return '#' + path + (s ? '?' + s : '');
}
const go = u => { location.hash = u.slice(1); };
const here = q => link(at().path.join('/'), q);

// ---------------------------------------------------------------------------------------------
// Общие куски

/** Цвет героя в отряде — цвет стихии; второй герой той же стихии бледнее, чтобы их не путать. */
function tint(k, team) {
  const e = hero(k).element, keys = (team || []).map(inSquad), i = keys.slice(0, Math.max(0, keys.indexOf(inSquad(k)))).filter(x => hero(x).element === e).length;
  return `--c:${i ? `color-mix(in oklab,var(--${e}),var(--ink) ${i * 38}%)` : `var(--${e || 'dim'})`};--g:var(--${e || 'dim'}-g)`;
}
/** Картинка из `ui/img`, если она есть: своих у проекта нет, они из игры. */
/** Близнецы: картинка одна на все стихии, у Путешественника без близнеца — Люмин. */
const twinKey = k => k.replace(/^(aether|lumine).+/, '$1').replace(/^traveler.*/, 'lumine');
const picture = (group, key) => meta.img?.[group]?.includes(key) && h('img', {src: `/img/${group}/${key}.webp`, alt: '', loading: 'lazy'});
const face = (k, cls = '', ...more) => h('span', {class: 'face ' + cls, style: tint(k), 'aria-hidden': 'true'}, picture('heroes', twinKey(k)) || h('b', {}, hero(k).name.slice(0, cls === 'round' ? 2 : 1)), more);
const arm = k => picture('weapons', k) && h('span', {class: 'arm', 'aria-hidden': 'true'}, picture('weapons', k));
const kv = rows => h('dl', {class: 'kv'}, rows.map(([a, b]) => [h('dt', {}, a), h('dd', {}, b)]));
const empty = (...x) => h('p', {class: 'dim'}, ...x);
const ELEMENT = {pyro: 'Пиро', hydro: 'Гидро', electro: 'Электро', cryo: 'Крио', anemo: 'Анемо', geo: 'Гео', dendro: 'Дендро'};
/** Четыре героя крупно: `cons` и `weapon` — если известны. */
const four = heroes => h('span', {class: 'four'}, heroes.map(x => h('span', {class: 'mem', style: tint(x.key, heroes.map(y => y.key))},
  face(x.key, '', x.cons != null && h('span', {class: 'cons'}, 'С' + x.cons)), h('strong', {}, hero(x.key).name), x.weapon && h('span', {class: 'dim small'}, weapon(x.weapon).name))));
/** Поле поиска и стихии; `draw(подходит)` — перерисовать список. Подходит ли набор героев — по началу слов в именах. */
function finder(placeholder, draw) {
  const run = () => {
    const w = input.value.toLowerCase().split(/[\s,]+/).filter(Boolean);
    draw(keys => w.every(x => keys.some(k => hero(k).name.toLowerCase().split(/[\s(]+/).some(n => n.startsWith(x)))) && (!pickEl || keys.some(k => hero(k).element === pickEl)), !!w.length || !!pickEl);
  };
  let pickEl = '';
  const input = h('input', {type: 'search', placeholder, 'aria-label': placeholder, oninput: run});
  const els = Object.entries(ELEMENT).map(([k, n]) => h('button', {class: 'elem', style: `--c:var(--${k})`, 'aria-pressed': 'false', onclick: () => { pickEl = pickEl === k ? '' : k; for (const b of els) b.setAttribute('aria-pressed', String(b.textContent === ELEMENT[pickEl])); run(); }}, n));
  run();
  return h('div', {class: 'row'}, input, els);
}

/** Круг цветом по героям. */
function circle(c) {
  return c.split(/([a-z_]\w*)/i).map(w => {
    const k = meta.alias[w] || w, e = everyone[inSquad(k)];
    return e && pick[k] ? h('span', {style: `color:var(--${e.element});font-weight:600`}, w) : w;
  });
}

// ---------------------------------------------------------------------------------------------
// База

const squadCard = (s, b) => h('a', {class: 'card team', href: link('squad/' + s.id, {h: null, q: null, r: null, l: levelKey(b.level)})},
  four(s.heroes.map(key => ({key}))),
  h('span', {class: 'row spread'}, h('span', {}, h('b', {class: 'dps'}, int(b.mean)), h('span', {class: 'dim'}, ' DPS')), h('span', {class: 'dim'}, many(s.rotations, 'ротация', 'ротации', 'ротаций'))),
  levelKey(b.level) && h('span', {class: 'dim small'}, levelName(levelKey(b.level))));

function pageSquads() {
  const who = at().q.get('h'), box = h('div', {class: 'groups'});
  const find = finder('Герои через пробел', fits => {
    const list = squads.filter(s => (!who || s.heroes.includes(inSquad(who))) && fits(s.heroes)), full = s => s.heroes.length === 4, usual = s => !levelKey(peak(s).level);
    const group = (name, v) => v.length > 0 && [name && h('h2', {}, name), h('div', {class: 'teams'}, v.map(s => squadCard(s, peak(s))))];
    box.replaceChildren(...[group('', list.filter(s => full(s) && usual(s))), group('На других созвездиях', list.filter(s => full(s) && !usual(s))), group('Неполные отряды', list.filter(s => !full(s)))].flat().filter(Boolean));
    if (!list.length) box.append(empty('Отрядов с такими героями в базе ещё нет.'));
  });
  return [
    h('div', {class: 'row spread'}, h('h1', {}, 'База отрядов'), h('span', {class: 'dim'}, 'Условия у всех одинаковые, созвездия на базовой линии')),
    find,
    who && h('div', {class: 'shared'}, h('span', {}, 'Отряды с героем: ', h('b', {}, hero(who).name)), h('a', {class: 'btn', href: link('squads', {h: null})}, 'Показать все')),
    box,
  ];
}

// ---------------------------------------------------------------------------------------------
// Персонажи

function pageHeroes() {
  const has = {};
  for (const s of squads) for (const k of s.heroes) { const b = has[k] ||= {n: 0, best: 0}; b.n++; b.best = Math.max(b.best, peak(s).mean); }
  const card = x => h('a', {class: 'card person', style: tint(x.key), href: link('squads', {h: x.key})}, face(x.key), h('span', {}, h('b', {}, x.name), h('span', {class: 'dim small'}, has[x.key] ? `${many(has[x.key].n, 'отряд', 'отряда', 'отрядов')}, до ${int(has[x.key].best)}` : 'отрядов ещё нет')));
  const all = Object.values(everyone).sort((a, b) => (has[b.key]?.best || 0) - (has[a.key]?.best || 0) || a.name.localeCompare(b.name, 'ru')), box = h('div', {class: 'people'}), more = h('button', {onclick: () => { every = !every; last(); }});
  let every = false, last;
  const find = finder('Имя', (fits, asked) => {
    (last = () => {
      box.replaceChildren(...all.filter(x => fits([x.key]) && (asked || every || has[x.key])).map(card));
      more.textContent = every ? 'Только с отрядами' : `Показать всех, ещё ${all.filter(x => !has[x.key]).length}`;
      more.hidden = asked;
    })();
  });
  return [h('h1', {}, 'Персонажи'), find, box, h('div', {}, more)];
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
  const d = await squad(id), v = view(d), saved = own.filter(x => squadId(x.heroes) === id);
  const tabs = [['', 'Отряд'], ...s.heroes.map(k => [k, hero(k).name, k]), ['calc', 'Расчёты']];
  const now = tabs.some(t => t[0] === tab) ? tab : '';
  const choose = (name, label, list, value) => h('label', {}, label, h('select', {onchange: e => go(here({[name]: e.target.value}))}, list.map(([k, n]) => h('option', {value: k, selected: k === value}, n))));
  return [
    h('div', {class: 'row spread'}, h('div', {class: 'row'}, h('a', {class: 'btn', href: link('squads', {r: null, l: null, e: null}), 'aria-label': 'К базе отрядов'}, '←'), h('h1', {}, team(s.heroes)), h('span', {class: 'chip'}, 'База')),
      v.cur.c && h('button', {class: 'main', onclick: guard(() => take(v.cur))}, 'Взять себе')),
    h('nav', {class: 'tabs', 'aria-label': 'Вкладки отряда'}, tabs.map(([k, n, who]) => h('a', {class: who && 'who', href: link(`squad/${id}${k && '/' + k}`), 'aria-current': k === now && 'page', 'aria-label': n}, who && face(who, 'round'), h('span', {}, n)))),
    h('div', {class: 'row strip'},
      choose('r', 'Ротация', v.rows.map(x => [x.r.id, `№${x.n}, ${dps(x.c)}`]), v.cur.r.id),
      choose('e', 'Энергия', [['', 'обычная'], ['none', 'без энергии']], v.energy === 'none' ? 'none' : ''),
      v.levels.length > 1 && choose('l', 'Созвездия', v.levels.map(l => [l, levelName(l)]), v.level)),
    now === '' && saved.length > 0 && h('div', {class: 'shared'}, h('span', {}, 'У вас есть такой отряд: ', h('b', {}, saved.map(x => x.name).join(', '))), h('a', {class: 'btn', href: '#own/' + id}, 'Открыть свой')),
    ...(now === '' ? tabTeam(s, v) : now === 'calc' ? tabCalc(s, d, v) : tabHero(s, v, now)),
  ];
}

// --- круг на шкале времени: общий кусок базы и своих отрядов

const fights = new Map();
/** Бой со следом: кто что нажимал и сколько урона нанёс. Считается на сервере один раз на вариант. */
function fight(m) {
  const key = JSON.stringify(m);
  if (!fights.has(key)) {
    const p = call('/api/eval', {items: [m], lag: [0, 10], rolls: 24, detail: true}).then(([x]) => { if (x.error) throw new Error(x.error); return x.detail; });
    p.catch(() => fights.delete(key));
    fights.set(key, p);
  }
  return fights.get(key);
}
const KEYS = {skill: ['E', 'Навык'], burst: ['Q', 'Взрыв стихии'], attack: ['Н', 'Обычные атаки'], charge: ['З', 'Заряженная атака'], dash: ['р', 'Рывок'], jump: ['п', 'Прыжок'], walk: ['ш', 'Шаг']};
function keyName(e) {
  const p = e.params || {}, [t, n] = KEYS[e.action] || [e.action, e.action];
  return e.action !== 'skill' ? [t, n] : p.unseal ? [t + p.unseal, 'Навык, печать ' + p.unseal] : p.hold ? ['E↓', 'Долгий навык'] : [t, n];
}
/** Действия по кругам: [{len, acts: [{who, t, name, a, b, n}]}]; атаки подряд — одним куском. */
function rounds(d) {
  const ends = d.closed.length >= 6 ? d.closed.slice(0, 6) : [...d.closed, d.end], ev = d.line.filter(e => e.swap || e.action && !e.auto);
  return ends.map((to, i) => {
    const from = i ? ends[i - 1] : 0, acts = [];
    ev.forEach((e, j) => {
      if (!e.action || e.action === 'wait' || e.f < from || e.f >= to) return;
      const a = e.f - from, b = Math.min(ev[j + 1]?.f ?? to, to) - from, [t, name] = keyName(e), last = acts.at(-1);
      if (e.action === 'attack' && last?.t === t && last.who === e.char && last.b === a) { last.b = b; last.n++; } else acts.push({who: e.char, t, name, a, b, n: 1, light: 'рпш'.includes(t)});
    });
    return {len: to - from, acts};
  });
}
/** Одинаковые круги подряд — одна кнопка: «2–6». */
function sameRounds(circles) {
  const out = [];
  circles.forEach((c, i) => { const l = out.at(-1); if (l && circles[l.from] === c) l.to = i; else out.push({from: i, to: i}); });
  return out;
}
let round = 1;
/** Ротация выбранного варианта: круг на шкале и доли урона. `href(герой)` — куда ведёт доля. */
function score(m, mean, href) {
  const box = h('div', {class: 'stack', 'aria-busy': 'true'}, h('div', {class: 'wait'}, 'Считаю круг…')), keys = m.heroes.map(x => x.key), sec = f => (f / 60).toFixed(1).replace('.', ',');
  const draw = d => {
    const list = rounds(d), same = sameRounds(m.circles).filter(g => g.from < list.length), g = same.find(g => round >= g.from && round <= g.to) || same.at(-1), c = list[g.from], pc = f => f / c.len * 100;
    const order = keys.map(k => ({k, a: c.acts.find(x => x.who === k)?.a ?? 1e9})).sort((x, y) => x.a - y.a).map(x => x.k);
    const line = k => h('div', {class: 'lane', style: `${tint(k, keys)};--s:${pc(300)}%`}, h('span', {class: 'name'}, face(k, 'round'), h('b', {}, hero(k).name)),
      h('div', {class: 'track'}, c.acts.filter(x => x.who === k).map(x => h('span', {class: x.light && 'light', style: `left:${pc(x.a)}%;width:${pc(x.b - x.a)}%`, title: `${x.name}${x.n > 1 ? ' ×' + x.n : ''}, ${sec(x.a)}–${sec(x.b)} с`}, pc(x.b - x.a) > 1.7 && x.t + (x.n > 1 ? x.n : '')))));
    box.removeAttribute('aria-busy');
    box.replaceChildren(
      h('div', {class: 'row spread'}, h('div', {class: 'row'}, h('span', {class: 'dim'}, 'Круг'), h('div', {class: 'seg', role: 'group', 'aria-label': 'Круг'}, same.map(x => h('button', {'aria-pressed': String(x === g), onclick: () => { round = x.from; draw(d); box.querySelector('.seg [aria-pressed=true]').focus(); }}, x.from === x.to ? x.from + 1 : `${x.from + 1}–${x.to + 1}`)))), h('span', {class: 'dim num'}, sec(c.len) + ' с')),
      h('div', {class: 'lanes', tabindex: '0', role: 'group', 'aria-label': 'Круг по времени'}, h('div', {class: 'lane axis'}, h('span', {class: 'name'}), h('div', {class: 'track'}, Array.from({length: Math.ceil(c.len / 300)}, (_, i) => pc(i * 300) < 94 && h('em', {style: `left:${pc(i * 300)}%`}, i * 5 + ' с')))), order.map(line)),
      h('p', {class: 'dim small'}, 'E — навык, E↓ — долгий навык, Q — взрыв, Н5 — пять обычных атак, З — заряженная, р — рывок. Время при средней задержке нажатий.'),
      h('div', {class: 'shares'}, m.heroes.map(x => { const v = d.heroes[x.key] || 0; return h(href ? 'a' : 'div', {class: 'share', href: href && href(x.key), style: tint(x.key, keys)}, face(x.key, 'round'), h('span', {}, h('b', {}, hero(x.key).name), h('span', {class: 'dim small'}, `С${x.cons}, ${weapon(x.weapon).name}`)), h('span', {class: 'num right'}, mean != null && h('b', {}, int(mean * v)), h('span', {class: 'dim small'}, pct(v))), h('u', {}, h('i', {style: `width:${v * 100}%`}))); })));
  };
  fight(m).then(draw).catch(e => { box.removeAttribute('aria-busy'); box.replaceChildren(empty('Круг не посчитан: ' + e.message)); });
  return box;
}
const gearCards = heroes => h('div', {class: 'gears'}, heroes.map(x => h('section', {class: 'card gear', style: tint(x.key, heroes.map(y => y.key))}, h('div', {class: 'cap'}, face(x.key), h('h3', {}, hero(x.key).name + twin(x.key), h('span', {class: 'dim small'}, `С${x.cons}, таланты ${x.talents.join('/')}`))),
  h('dl', {}, [['Оружие', x.weapon ? [arm(x.weapon), `${weapon(x.weapon).name}, R${x.refine}`] : 'не выбрано'], ['Артефакты', setsName(x)], ['Главные статы', [x.sands, x.goblet, x.circlet].map(k => STAT[k] || '—').join(' / ')], ['Свободные роллы', rolls(x) || 'нет']].map(([a, b]) => h('div', {}, h('dt', {}, a), h('dd', {}, b)))))));

/** Снаряжение героя без статов. */
const gearKey = x => x.weapon + '|' + x.sets.map(p => p.key + p.count).sort().join();

// --- вкладка «Отряд»

const setsName = x => (x.sets || []).map(p => setName(p.key) + (p.count < 4 ? ` (${p.count})` : '')).join(' + ') || 'без сета';
function tabTeam(s, v) {
  const c = v.cur.c;
  return [
    h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h2', {}, `Ротация №${v.cur.n}`, h('span', {class: 'dim'}, ` от ${v.cur.r.author}`)), h('span', {}, h('b', {class: 'dps'}, dps(c)), c && plays(c) && h('span', {class: 'dim num'}, ` ± ${int(c.se)} DPS`))),
      c ? score(model(v.cur), plays(c) ? c.mean : null, k => link(`squad/${s.id}/${inSquad(k)}`)) : empty('На этих условиях ротацию ещё не считали.')),
    h('section', {class: 'card list'}, h('div', {class: 'row spread head'}, h('h2', {}, 'Ротации отряда'), h('span', {class: 'dim small'}, 'Лучшая сборка из посчитанных')), v.rows.map(x => rotation(x, v))),
    c && h('h2', {}, 'Состав'), c && gearCards(c.heroes),
  ];
}
function rotation(x, v) {
  const on = x === v.cur, more = h('div', {class: 'more', hidden: true});
  const head = h('button', {'aria-expanded': 'false', onclick: () => {
    more.hidden = !more.hidden;
    head.setAttribute('aria-expanded', String(!more.hidden));
    if (!more.childNodes.length) more.append(
      h('dl', {class: 'code'}, sameRounds(x.r.circles).map(g => [h('dt', {}, g.from === g.to ? g.from + 1 : `${g.from + 1}–${g.to + 1}`), h('dd', {}, circle(x.r.circles[g.from]))])),
      h('div', {class: 'row'}, !on && h('a', {class: 'btn main', href: here({r: x.r.id})}, 'Выбрать эту'), x.c && h('button', {onclick: guard(() => take(x))}, 'Взять себе'), x.c && h('button', {onclick: guard(() => copyConfig(x))}, 'Скопировать конфиг'), h('span', {class: 'dim small'}, `Добавлена ${x.r.added.split('-').reverse().join('.')}`)));
  }}, h('span', {class: 'dps' + (x.c && !plays(x.c) ? ' no' : '')}, dps(x.c)), h('span', {class: 'by'}, x.r.author), h('span', {class: 'text'}, circle(x.r.circles.join('; '))), on && h('span', {class: 'mark'}, 'выбрана'));
  return h('div', {class: 'rot' + (on ? ' on' : '')}, head, more);
}
const model = x => ({heroes: x.c.heroes, circles: x.r.circles, dry: x.c.energy === 'none'});
async function take(x) {
  const {id} = await call('/api/save', {id: null, name: `${hero(x.r.order[0]).name}, из базы №${x.n}`, model: model(x), rating: {mean: x.c.mean, se: x.c.se, lag: [0, 10]}});
  await loadOwn();
  go(`#own/${squadId(x.c.heroes.map(y => y.key))}/${encodeURIComponent(id)}`);
  say('Отряд появился в «Моих отрядах». Ротация и сборка там ваши: меняйте как угодно.');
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
    const all = [...best.values()], first = all[0];
    return h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h2', {}, name), h('span', {class: 'dim small'}, all.length > 1 ? `Посчитано ${all.length}` : 'Замены ещё не считали')), all.length ? h('div', {class: 'ranks'}, all.map(c => h('div', {class: 'rank'},
      h('span', {}, label(at(c)), h('span', {class: 'dim small'}, ` №${num(c.rotation)}`), others(c, first)), h('span', {class: 'num right'}, h('b', {}, int(c.mean)), c !== first && h('span', {class: 'dim small'}, pct(c.mean / first.mean - 1))), h('u', {}, h('i', {style: `width:${c.mean / first.mean * 100}%`}))))) : empty('Здесь ещё ничего не считали.'));
  };
  const cls = meta.heroes.find(x => inSquad(x.key) === k)?.class, rest = meta.unknown[cls] || 0;
  const now = list[0] && at(list[0]);
  const swaps = squads.filter(x => x.id !== s.id && !x.heroes.includes(k) && x.heroes.length === s.heroes.length && s.heroes.filter(y => y !== k).every(y => x.heroes.includes(y)));
  return [
    h('section', {class: 'card banner', style: tint(k)}, face(k), h('div', {}, h('h2', {}, hero(k).name), now ? [h('p', {}, `С${now.cons}, ${weapon(now.weapon).name}, R${now.refine}`), h('p', {class: 'dim'}, setsName(now))] : empty('С этой ротацией ещё ничего не посчитано.')),
      h('div', {class: 'seg', role: 'group', 'aria-label': 'Ротация для ростера'}, [['С лучшей ротацией', true], ['С выбранной', false]].map(([n, e]) => h('button', {'aria-pressed': String(every === e), onclick: () => { every = e; route(); }}, n)))),
    h('div', {class: 'two', style: tint(k)}, h('div', {class: 'stack'}, table('Оружие', x => x.weapon, x => [arm(x.weapon), `${weapon(x.weapon).name}, R${x.refine}`]),
      rest > 0 && empty(`Ещё ${many(rest, 'оружие', 'оружия', 'оружий')} этого класса симулятор пока не умеет.`)),
    h('div', {class: 'stack'}, table('Артефакты', x => x.sets.map(p => p.key + p.count).join(), setsName), now && h('section', {class: 'card'}, h('h2', {}, 'Статы в лучшей сборке'), stats(now)),
      h('section', {class: 'card'}, h('h2', {}, 'Кем заменить'), swaps.length ? swaps.map(x => { const n = x.heroes.find(y => !s.heroes.includes(y)); return h('a', {class: 'swap', href: link(`squad/${x.id}/${n}`, {r: null, l: null})}, face(n, 'round'), h('span', {}, h('b', {}, hero(n).name), h('span', {class: 'dim small'}, 'те же трое, ' + int(peak(x).mean)))); }) : empty('Отрядов с теми же тремя героями ещё нет.')))),
    empty('После каждой замены статы отряда подобраны заново. Это лучшее из посчитанного, а не предел.')];
}
const STAT = {hp: 'HP', 'hp%': 'HP %', atk: 'АТК', 'atk%': 'АТК %', def: 'ЗАЩ', 'def%': 'ЗАЩ %', em: 'МС', er: 'ВЭ', cr: 'КШ', cd: 'КУ', heal: 'Лечение', 'pyro%': 'Пиро', 'hydro%': 'Гидро', 'cryo%': 'Крио', 'electro%': 'Электро', 'anemo%': 'Анемо', 'geo%': 'Гео', 'dendro%': 'Дендро', 'phys%': 'Физ. урон'};
const rolls = x => (x.free || []).map((n, i) => n > 0 && `${STAT[meta.subs[i]]} +${n}`).filter(Boolean).join(', ');
const stats = x => kv([['Пески', STAT[x.sands]], ['Кубок', STAT[x.goblet]], ['Корона', STAT[x.circlet]], ['Свободные роллы', rolls(x)]]);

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
    c.on ? [h('div', {class: 'row spread'}, h('span', {}, `Идёт: ${c.title}`), h('span', {class: 'num'}, `${c.done} из ${c.all}`)), h('div', {class: 'progress', role: 'img', 'aria-label': `Готово ${c.done} из ${c.all}`}, h('i', {style: `width:${c.all ? c.done / c.all * 100 : 0}%`})), h('div', {class: 'row'}, h('button', {onclick: stopCount}, 'Остановить'), h('span', {class: 'dim small'}, 'Можно уйти на другую страницу, но не закрывать вкладку. Посчитанное уже в базе.'))]
      : [empty('Сначала замены по одной, потом сочетания лучших. Каждой сборке статы подбираются заново.'), h('div', {class: 'row'}, h('button', {class: 'main', disabled: !v.cur.c || !plays(v.cur.c), onclick: run}, 'Считать дальше'), c.done > 0 && h('span', {class: 'dim small'}, `В прошлый раз посчитано ${c.done}`))],
    c.error && h('p', {class: 'dim small'}, 'Последняя ошибка: ' + c.error));
}
function tabCalc(s, d, v) {
  const of = d.calcs.filter(c => c.rotation === v.cur.r.id && c.energy === v.energy && levelKey(c.level) === v.level), c = v.cur.c;
  const n = (k, f) => new Set(of.map(x => f(x.heroes.find(y => inSquad(y.key) === k)))).size;
  return [h('div', {class: 'two'},
    h('section', {class: 'card'}, h('h2', {}, `Ротация №${v.cur.n}: что посчитано`), h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, 'Герой'), h('th', {}, 'Оружия'), h('th', {}, 'Сетов'))), h('tbody', {}, s.heroes.map(k => h('tr', {}, h('td', {}, hero(k).name), h('td', {class: 'num'}, n(k, x => x.weapon)), h('td', {class: 'num'}, n(k, x => x.sets.map(p => p.key).join())))))),
      empty(`Всего сборок с этой ротацией: ${of.length}, из них сочетаний нескольких замен: ${of.filter(x => c && x.heroes.filter((y, i) => gearKey(y) !== gearKey(c.heroes[i])).length > 1).length}.`)),
    h('div', {class: 'stack'}, countBox(s, d, v), c && plays(c) && h('section', {class: 'card'}, h('h2', {}, 'Как посчитано число'), kv([['DPS', `${int(c.mean)} ± ${int(c.se)}`], ['Худший бой', int(c.min)], ['Все круги собрались', `${c.whole} из ${c.rolls}`], ...(c.delay == null ? [] : [['Задержка в конце', c.delay ? many(c.delay, 'кадр', 'кадра', 'кадров') : 'нет']]), ['Симулятор', `${c.engine}, версия ${c.version}`], ['Посчитал', c.by]]), empty('Шесть кругов, случайная энергия и задержка 0–10 кадров перед каждым действием. ', c.delay == null ? 'Последний круг длится столько, сколько в среднем круги со второго по пятый.' : 'После последнего действия бой длится столько, сколько выгодно, не дольше 10 с.', ' Повтор даёт то же число.'))))];
}

// ---------------------------------------------------------------------------------------------
// Мои отряды. Варианты на одних и тех же героев — стопка: в списке одна плитка, внутри переключатель.

async function loadOwn() { own = (await call('/api/variants')).items.filter(x => x.mine); }
const edit = x => '/old#' + encodeURIComponent(x.id);
function stacks() {
  const m = new Map();
  for (const x of own) { const k = squadId(x.heroes); if (!m.has(k)) m.set(k, []); m.get(k).push(x); }
  return [...m].map(([id, v]) => ({id, v: v.sort((a, b) => (b.rating?.mean || 0) - (a.rating?.mean || 0) || b.time - a.time)}));
}
function pageOwn(id, variant) {
  const all = stacks(), s = all.find(x => x.id === id);
  if (id === undefined || !s) return [
    h('div', {class: 'row spread'}, h('h1', {}, 'Мои отряды'), h('a', {class: 'btn main', href: '/old#new'}, 'Собрать отряд')),
    all.length ? h('div', {class: 'teams'}, all.map(({id, v}) => h('a', {class: 'card team' + (v.length > 1 ? ' pile' : ''), href: id ? '#own/' + id : edit(v[0])}, h('h2', {}, v[0].name), four(v[0].model.heroes),
      h('span', {class: 'row spread'}, v[0].rating ? h('span', {}, h('b', {class: 'dps'}, int(v[0].rating.mean)), h('span', {class: 'dim'}, ' DPS')) : h('span', {class: 'dim'}, 'ещё не посчитан'), v.length > 1 && h('span', {class: 'dim'}, many(v.length, 'вариант', 'варианта', 'вариантов'))))))
      : h('section', {class: 'card none'}, h('h2', {}, 'Своих отрядов пока нет'), empty('Возьмите отряд из базы и меняйте его как угодно или соберите с нуля. Герои и оружие, которых у вас нет в игре, тоже годятся.'), h('div', {class: 'row'}, h('a', {class: 'btn main', href: '#squads'}, 'Открыть базу'), h('a', {class: 'btn', href: '/old#new'}, 'Собрать с нуля'))),
  ];
  const x = s.v.find(y => y.id === decodeURIComponent(variant || '')) || s.v[0], shared = squads.find(y => y.id === id), full = x.model.circles.length > 0 && x.model.heroes.every(y => y.weapon);
  return [
    h('div', {class: 'row spread'}, h('div', {class: 'row'}, h('a', {class: 'btn', href: '#own', 'aria-label': 'К моим отрядам'}, '←'), h('h1', {}, x.name)), h('a', {class: 'btn main', href: edit(x)}, 'Править')),
    s.v.length > 1 && h('nav', {class: 'tabs', 'aria-label': 'Варианты отряда'}, s.v.map(y => h('a', {href: `#own/${id}/${encodeURIComponent(y.id)}`, 'aria-current': y === x && 'page'}, h('span', {}, y.name), y.rating && h('span', {class: 'num'}, int(y.rating.mean))))),
    shared && h('div', {class: 'shared'}, h('span', {}, h('b', {}, 'В базе: '), `${many(shared.rotations, 'ротация', 'ротации', 'ротаций')} этого отряда, до ${int(peak(shared).mean)} DPS`), h('a', {class: 'btn', href: '#squad/' + id}, 'Открыть в базе')),
    h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('h2', {}, 'Ротация', x.dry && h('span', {class: 'dim'}, ' без энергии')), x.rating && h('span', {}, h('b', {class: 'dps'}, int(x.rating.mean)), h('span', {class: 'dim num'}, ` ± ${int(x.rating.se)} DPS`))),
      full ? score(x.model, x.rating?.mean ?? null) : empty('Отряд ещё не дособран. Откройте «Править» и добавьте недостающее.')),
    h('h2', {}, 'Состав'), gearCards(x.model.heroes),
  ];
}

// ---------------------------------------------------------------------------------------------

let turn = 0;
async function route() {
  const {path} = at(), t = ++turn, page = path[0] || 'squads';
  const light = localStorage.getItem('theme') === 'light';
  document.documentElement.classList.toggle('light', light);
  $('nav').replaceChildren(...[['squads', 'База'], ['heroes', 'Персонажи'], ['own', 'Мои отряды']].map(([k, n]) => h('a', {class: k === 'squads' && 'common', href: '#' + k, 'aria-current': (page === k || k === 'squads' && page === 'squad') && 'page'}, n)),
    ...counting.on ? [h('span', {class: 'busy small'}, `Считаю: ${counting.done} из ${counting.all}`)] : [],
    h('a', {class: 'end', href: '/old'}, 'Редактор и поиск'), h('button', {onclick: () => { localStorage.setItem('theme', light ? 'dark' : 'light'); route(); }}, light ? 'Тёмная тема' : 'Светлая тема'));
  let v;
  try {
    v = page === 'squad' ? await pageSquad(path[1], path[2] || '') : page === 'heroes' ? pageHeroes() : page === 'own' ? pageOwn(path[1], path[2]) : pageSquads();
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
addEventListener('hashchange', e => {
  const place = u => (u.split('#')[1] || '').split('?')[0];
  route().then(() => { if (place(e.oldURL) !== place(e.newURL)) scrollTo(0, 0); });
});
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
