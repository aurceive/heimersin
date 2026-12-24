'use strict';
// Страница heimersin (docs/app.md): список вариантов, ротация, сборка, разбор урона и поиск. Считает сервер.

const $ = id => document.getElementById(id);
/** Элемент: `h('p', {class: 'dim'}, 'текст', узел)`. Текст всегда вставляется как текст. */
function h(tag, attrs, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v === false || v == null) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'value') e.value = v;
    else if (k === 'checked') e.checked = v;
    else if (k === 'style') e.style.cssText = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  e.append(...kids.flat(9).filter(x => x != null && x !== false));
  return e;
}
const int = x => Math.round(x).toLocaleString('ru-RU');
const dec = (x, n = 1) => x.toFixed(n).replace('.', ',').replace('-', '−');
const pct = (x, n = 0) => dec(x * 100, n) + ' %';
const copy = x => JSON.parse(JSON.stringify(x));
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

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
// Слова

const STAT = {hp: 'HP', 'hp%': 'HP %', atk: 'АТК', 'atk%': 'АТК %', def: 'ЗАЩ', 'def%': 'ЗАЩ %', em: 'МС', er: 'ВЭ', cr: 'КШ', cd: 'КУ', heal: 'Лечение', 'pyro%': 'Пиро', 'hydro%': 'Гидро', 'cryo%': 'Крио', 'electro%': 'Электро', 'anemo%': 'Анемо', 'geo%': 'Гео', 'dendro%': 'Дендро', 'phys%': 'Физ. урон'};
const GIVE = {hp: 'HP', hpp: 'HP', atk: 'АТК', atkp: 'АТК', def: 'ЗАЩ', defp: 'ЗАЩ', em: 'МС', er: 'ВЭ', cr: 'КШ', cd: 'КУ', dmgp: 'урона', rb: 'бонус реакций', pyrop: 'пиро', hydrop: 'гидро', cryop: 'крио', electrop: 'электро', anemop: 'анемо', geop: 'гео', dendrop: 'дендро', phyp: 'физ.'};
const FLAT = ['hp', 'atk', 'def', 'em'];
const SLOTS = 4;
const LAGS = [[0, 10], [0, 4], [0, 20], [0, 0]];
const lagName = l => l[1] === 0 ? 'без задержки' : `${l[0]}–${l[1]} кадров`;
const ELEMENTS = {pyro: 'Пиро', hydro: 'Гидро', anemo: 'Анемо', electro: 'Электро', dendro: 'Дендро', cryo: 'Крио', geo: 'Гео'};
const weapon = k => meta.weapons.find(x => x.key === k);
const setName = k => (meta.sets.find(x => x.key === k) || {name: k}).name;

let meta, heroes = {}, items = [], cur = null, tab = 'rotation', job = null, open = new Set();
const hero = k => heroes[k] || {key: k, name: k, element: ''};
const color = k => `--c:var(--${hero(k).element || 'dim'})`;
const team = m => m.heroes.map(x => hero(x.key).name).join(', ');

/** Подпись действия; второе значение — вид. */
function act(a, m) {
  const [what, n] = a.split(':');
  const soft = what.endsWith('?'), w = what.replace('?', '');
  const p = Object.fromEntries([...w.matchAll(/(\w+)=(\d+)/g)].map(x => [x[1], +x[2]]));
  const base = w.split('[')[0];
  switch (base) {
    case 'attack': { const k = +(n || 1); return [k <= 5 ? 'н' + k : k + ' атак', '']; }
    case 'skill': {
      const t = p.unseal ? `Е: печать (${m.heroes[p.unseal - 1] ? hero(m.heroes[p.unseal - 1].key).name : p.unseal})` : p.hold ? 'Е удерж.' : p.recast ? 'Е повтор' : 'Е';
      return [soft ? t + ', если готов' : t, soft ? 'if' : 'cast'];
    }
    case 'burst': return soft ? ['Q, если готов', 'if'] : ['Q', 'cast'];
    case 'charge': return [p.frames ? `луч ${dec(p.frames / 60, 0)} с` : 'заряж.', ''];
    case 'dash': return ['рывок', ''];
    case 'jump': return ['прыжок', ''];
    case 'walk': return ['шаг', ''];
    case 'aim': return ['прицел', ''];
    case 'swap': return ['смена', ''];
    default: return [a, 'odd'];
  }
}
/** Круг по выходам: [{who, acts}]; незнакомое — с пометкой. */
function exits(c) {
  const out = [];
  for (const e of c.split(';').map(s => s.trim()).filter(Boolean)) {
    const w = e.match(/^wait\((\d+)\)$/);
    if (w) { out.push({who: null, acts: [`пауза ${w[1]}`], plain: true}); continue; }
    const i = e.indexOf(' ');
    const who = i < 0 ? e : e.slice(0, i);
    const key = meta.alias[who] || who;
    const acts = i < 0 ? [] : e.slice(i + 1).split(',').map(s => s.trim()).filter(Boolean);
    const last = out.at(-1);
    if (last && last.who === key) last.acts.push(...acts); else out.push({who: key, acts});
  }
  // атаки подряд продолжают одну серию: н4 и ещё одна — это н5
  const hits = a => (a.match(/^attack(?::(\d+))?$/) || []).length ? +(a.split(':')[1] || 1) : 0;
  for (const e of out) e.acts = e.acts.reduce((v, a) => (v.length && hits(a) && hits(v.at(-1)) ? [...v.slice(0, -1), `attack:${hits(a) + hits(v.at(-1))}`] : [...v, a]), []);
  return out;
}
/** Реакция, которой ананке не умеет, у этих героев; пусто — всё умеет. */
function clash(keys) {
  const of = e => keys.find(k => hero(k).element === e);
  const c = (meta.clashes || []).find(([a, b]) => of(a) && of(b));
  return c ? `Ананке пока не умеет реакцию «${c[2]}» (${ELEMENTS[c[0]]} и ${ELEMENTS[c[1]]}): ${hero(of(c[0])).name} и ${hero(of(c[1])).name} в одном отряде не посчитаются.` : '';
}
/** Ошибка боя по-русски, если она из известных. */
function explain(e) {
  const c = e.match(/(\w+) c(\d)\+? is not implemented/);
  return c ? `${hero(meta.alias[c[1]] || c[1]).name}: созвездия с С${c[2]} ананке пока не умеет.` : 'Бой не сыгрался: ' + e;
}
/** Что мешает считать; пусто — можно. */
function trouble(m) {
  if (!m.heroes.length) return 'Выберите от одного до четырёх героев.';
  const no = clash(m.heroes.map(x => x.key));
  if (no) return no;
  const c = m.circles.map(x => x.trim());
  if (!c.some(Boolean)) return 'Ротации ещё нет. Запустите поиск или впишите шесть кругов.';
  const k = c.findIndex(x => !x);
  if (c.length !== 6 || k >= 0) return `Круг ${k + 1} пуст: в бою ровно шесть кругов.`;
  const own = m.heroes.map(x => x.key);
  for (const [i, x] of c.entries())
    for (const e of exits(x)) if (e.who && !own.includes(e.who)) return `Круг ${i + 1}: «${e.who}» не из этого отряда.`;
  const idle = own.find(k => !c.some(x => x.includes('{') || exits(x).some(e => e.who === k)));
  if (idle) return `${hero(idle).name} ни разу не выходит в ротации. Впишите выходы в круги или запустите поиск.`;
  for (const x of m.heroes) { const n = x.free.reduce((a, b) => a + b); if (n !== 20) return `${hero(x.key).name}: свободных роллов ${n}, должно быть 20.`; }
  return '';
}

// ---------------------------------------------------------------------------------------------
// Главная: как в giplest — вводный блок, новый отряд и плитки. Адрес варианта — после решётки, без него — главная

async function load() {
  const v = await call('/api/variants');
  items = v.items;
  if (!cur && !location.hash.slice(1)) home();
  if (v.bad.length) say('Не прочитались: ' + v.bad.join('; '));
}
/** Перейти к варианту, без номера — на главную. */
function go(id = '') {
  const to = encodeURIComponent(id);
  if (location.hash.slice(1) === to) route(); else location.hash = to;
}
function route() {
  const id = decodeURIComponent(location.hash.slice(1));
  if (id === 'new') fresh(); else if (id) show(id); else home();
}
const day = new Intl.DateTimeFormat('ru-RU', {day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit'});
function home() {
  cur = null;
  tab = 'rotation';
  clearTimeout(timer);
  document.title = 'heimersin';
  $('crumb').textContent = '';
  const mine = items.filter(e => e.mine), best = items.filter(e => !e.mine);
  $('main').replaceChildren(
    h('section', {class: 'intro'}, h('h1', {}, 'Отряды и ротации'),
      h('p', {}, 'Соберите отряд, а heimersin найдёт ему ротацию и артефакты и посчитает урон.'),
      h('p', {}, h('button', {class: 'link', onclick: importText}, 'Открыть конфиг gcsim'), ' — если ротация уже есть.')),
    h('a', {class: 'new-team', href: '#new'}, '+ Новый отряд'),
    h('h2', {class: 'group'}, 'Мои отряды'),
    mine.length ? h('div', {class: 'tiles'}, mine.map(e => tile(e, e.name))) : h('p', {class: 'dim'}, 'Своих отрядов пока нет. Можно собрать новый или открыть рекорд и сохранить его как свой.'),
    h('h2', {class: 'group'}, 'Рекорды проекта'),
    h('div', {class: 'tiles'}, best.map(e => tile(e, hero(carryOf(e)).name))),
    h('p', {class: 'dim small'}, 'Свои отряды лежат файлами в папке saved.'));
  drawJob();
}
function tile(e, name) {
  return h('a', {class: 'tile', href: '#' + encodeURIComponent(e.id)},
    h('strong', {}, name), h('span', {class: 'dps num', title: 'DPS'}, e.rating ? int(e.rating.mean) : '—'),
    h('ul', {}, Array.from({length: SLOTS}, (_, i) => e.heroes[i]).map(k => k ? h('li', {}, h('i', {class: 'dot', style: color(k)}), hero(k).name) : h('li', {class: 'dim'}, h('i', {class: 'dot none'}), 'пусто'))),
    h('small', {}, [e.dry && 'без энергии', draft(e.id) && 'не сохранён', e.mine && day.format(e.time * 1000)].filter(Boolean).map(t => h('span', {}, t))));
}
/** Герой, по которому назван рекорд: первый в сборке отряда. */
const carryOf = e => ({user: 'anastasya', varka: 'varka', flins: 'flins', sandrone: 'sandrone', mitya: 'mitya', mizuki: 'yumemizukimizuki'})[e.id.split(/[:/]/)[1]] || e.heroes[0];

// ---------------------------------------------------------------------------------------------
// Открытый вариант. Правки живут в браузере, пока их не сохранят или не отменят

const draft = id => { try { return JSON.parse(localStorage.getItem('draft:' + id)); } catch { return null; } };
function setDraft(id, m) { try { m ? localStorage.setItem('draft:' + id, JSON.stringify(m)) : localStorage.removeItem('draft:' + id); } catch { /* не сохранится до перезагрузки */ } }

let lag = [0, 10];
function show(id) {
  const e = items.find(x => x.id === id);
  if (!e) { cur = null; $('crumb').textContent = ''; $('main').replaceChildren(h('p', {}, 'Такого отряда нет.'), h('p', {}, h('a', {href: '#'}, 'На главную'))); drawJob(); return; }
  cur = {...e, base: e.model, model: draft(e.id) || copy(e.model), lag, result: null, error: '', busy: false, turn: 0, name: e.mine ? e.name : `${hero(carryOf(e)).name}: ${e.dry ? 'рекорд без энергии' : 'рекорд'}`};
  open.clear();
  if (!cur.model.heroes.length) tab = 'team';
  $('crumb').textContent = e.mine ? 'Мой отряд' : 'Рекорд проекта';
  document.title = cur.name;
  scrollTo(0, 0);
  draw();
  drawJob();
  count();
}
/** Новый отряд: пустая страница; файл появляется с первым героем. */
function fresh() {
  const m = {heroes: [], circles: [], dry: false};
  cur = {id: 'new', mine: true, base: m, model: copy(m), lag, result: null, error: '', busy: false, turn: 0, name: 'Новый отряд'};
  tab = 'team';
  open.clear();
  Object.assign(find, {text: '', group: ''});
  $('crumb').textContent = 'Мой отряд';
  document.title = cur.name;
  scrollTo(0, 0);
  count();
  drawJob();
}
/** Свой отряд без ротации сохраняется сам: терять в нём нечего. */
const auto = c => c.mine && ![...c.base.circles, ...c.model.circles].some(x => x.trim());
async function keep(c) {
  if (c.saving || same(c.model, c.base)) return;
  c.saving = true;
  const m = copy(c.model), was = c.id;
  try {
    if (was === 'new') c.name = `${hero(m.heroes[0].key).name}: новый отряд`;
    const {id} = await store(was === 'new' ? null : was, c.name, m, null);
    c.id = id;
    c.base = m;
    setDraft(was, null);
    setDraft(id, same(c.model, m) ? null : c.model);
    if (was === 'new' && cur === c) { history.replaceState(null, '', '#' + encodeURIComponent(id)); document.title = c.name; }
    await load();
  } catch (e) { say(e.message); c.saving = false; return; }
  c.saving = false;
  if (cur === c) drawHead();
  if (auto(c)) keep(c);
}
let timer;
/** Модель изменилась: запомнить, перерисовать нужное и пересчитать, когда правки утихнут. */
function changed(redraw = true) {
  setDraft(cur.id, same(cur.model, cur.base) ? null : cur.model);
  if (redraw) draw(); else drawHead();
  if (auto(cur)) keep(cur);
  clearTimeout(timer);
  timer = setTimeout(count, 700);
}
async function count() {
  if (!cur) return;
  const c = cur, turn = ++c.turn;
  c.error = trouble(c.model);
  if (c.error) { c.result = null; c.busy = false; return cur === c && draw(); }
  c.busy = true;
  drawHead();
  const edited = !same(c.model, c.base) && !trouble(c.base);
  try {
    const v = await call('/api/eval', {items: [c.model], lag: c.lag, rolls: 300, detail: true});
    if (cur !== c || c.turn !== turn) return;
    c.error = v[0].error ? explain(v[0].error) : '';
    c.result = v[0].error ? null : v[0];
    c.versus = null;
    if (c.result && edited) {
      const b = await call('/api/eval', {items: [c.base], lag: c.lag, rolls: 300, detail: false});
      if (cur !== c || c.turn !== turn) return;
      if (!b[0].error) c.versus = pair(c.result.each, b[0].each);
    }
  } catch (e) {
    if (cur !== c || c.turn !== turn) return;
    c.error = e.message;
    c.result = null;
  }
  c.busy = false;
  draw();
}
/** Разница на одних и тех же раскладах, доля, и её ошибка. */
function pair(a, b) {
  const n = a.length, m = b.reduce((x, y) => x + y) / n, d = a.map((x, i) => (x - b[i]) / m), k = d.reduce((x, y) => x + y) / n;
  return [k, Math.sqrt(d.reduce((x, y) => x + (y - k) ** 2, 0) / (n - 1) / n)];
}

const store = (id, name, model, r) => call('/api/save', {id, name, model, rating: r ? {mean: r.mean, se: r.se, lag: cur.lag} : null});
const save = guard(async (asNew, name) => {
  const v = await store(asNew ? null : cur.id, name, cur.model, cur.result);
  setDraft(cur.id, null);
  await load();
  go(v.id);
  say('Сохранено');
});

function draw() {
  if (!cur) return;
  const at = document.activeElement, focus = at && at.id, sel = at && at.selectionStart;
  $('main').replaceChildren(h('div', {id: 'head', style: 'display:grid;gap:20px'}), tabs(), ({team: squad, rotation, gear, detail, search})[tab]());
  drawHead();
  const e = focus && $(focus);
  if (e) { e.focus(); try { e.setSelectionRange(sel, sel); } catch { /* не поле ввода */ } }
}
function drawHead() {
  if (!$('head')) return;
  const c = cur, r = c.result, born = c.id !== 'new', dirty = !same(c.model, c.base) && !auto(c);
  const top = h('div', {class: 'top'},
    h('h2', {}, c.name),
    h('div', {class: 'row'},
      dirty && c.mine && h('button', {class: 'main', onclick: () => save(false, c.name)}, 'Сохранить'),
      dirty && h('button', {onclick: () => { c.model = copy(c.base); changed(); }}, 'Вернуть как было'),
      born && h('button', {onclick: saveAs}, dirty ? 'Сохранить как…' : 'Сделать копию'),
      born && h('button', {onclick: showText}, 'Конфиг gcsim'),
      born && c.mine && h('button', {onclick: rename}, 'Имя'),
      born && c.mine && h('button', {onclick: remove}, 'Удалить')));
  const conds = h('div', {class: 'conds'},
    h('label', {class: 'field'}, 'Задержка перед действием', h('select', {id: 'lag', onchange: e => { lag = c.lag = LAGS[e.target.value]; count(); }}, LAGS.map((l, i) => h('option', {value: i, selected: same(l, c.lag)}, lagName(l) + (i ? '' : ', как в проекте'))))),
    h('label', {class: 'field'}, 'Энергия', h('select', {id: 'dry', onchange: e => { c.model.dry = e.target.value === '1'; changed(); }}, h('option', {value: 0, selected: !c.model.dry}, 'обычная'), h('option', {value: 1, selected: c.model.dry}, 'без энергии'))));
  const fact = (a, b, k) => h('div', {}, h('dt', {}, a), h('dd', {class: 'num ' + (k || '')}, b));
  const vs = c.versus;
  const body = r ? [
    h('div', {}, h('div', {class: 'big'}, int(r.mean)), h('p', {class: 'dim small'}, `DPS ± ${int(r.se)}, ${r.each.length} боёв`)),
    h('dl', {class: 'facts', style: 'margin:0'},
      vs && dirty && fact('К исходному варианту', `${vs[0] >= 0 ? '+' : ''}${dec(vs[0] * 100, 2)} ± ${dec(vs[1] * 100, 2)} %`, vs[0] > vs[1] ? 'good' : vs[0] < -vs[1] ? 'bad' : ''),
      fact('Худший бой', int(r.min)), fact('Длина боя', dec(r.seconds) + ' с'), fact('Круг в среднем', dec(r.seconds / 6) + ' с'))]
    : [h('div', {}, h('div', {class: 'big'}, c.busy ? '…' : '—'), h('p', {class: 'dim small'}, 'DPS')), h('p', {class: 'dim'}, c.busy ? 'Считаю 300 боёв…' : 'Пока считать нечего.')];
  const moved = c.model.circles.some(x => x.trim()) && !same(c.model.heroes.map(x => x.key).sort(), c.base.heroes.map(x => x.key).sort());
  const notes = [c.error, moved && !clash(c.model.heroes.map(x => x.key)) && 'Состав изменился, а ротация осталась от прежнего. Лучшую для нового найдёт «Поиск».', r && r.skipped ? `В ${r.skipped} боях из ${r.each.length} есть действие, которое сыграть нельзя: оно пропущено, а gcsim на нём остановится.` : '', r && r.whole < r.each.length ? `В ${r.each.length - r.whole} боях не набралось шести кругов: скорее всего, не хватило энергии.` : ''].filter(Boolean);
  $('head').replaceChildren(top, roster(), tab !== 'team' || c.model.circles.some(x => x.trim()) ? h('div', {class: 'score' + (c.busy && r ? ' old' : ''), 'aria-busy': String(c.busy)}, body, conds) : '', ...notes.map(t => h('p', {class: 'note' + (/^(Ротации ещё нет|Состав изменился|Выберите)/.test(t) ? ' calm' : '')}, t, /поиск|«Поиск»/.test(t) && tab !== 'search' && h('button', {class: 'link', onclick: () => { tab = 'search'; draw(); }}, 'К поиску'))));
}
/** Отряд строкой: герой открывает окно замены, пустое место — добавления. */
function roster() {
  const m = cur.model;
  return h('div', {class: 'roster', role: 'group', 'aria-label': 'Отряд'},
    m.heroes.map((x, n) => h('button', {id: 'r' + n, class: 'place', style: color(x.key), title: 'Сменить или убрать', onclick: () => pickHero(n)}, h('i', {class: 'dot'}), h('b', {}, hero(x.key).name), h('span', {}, 'С' + x.cons))),
    Array.from({length: SLOTS - m.heroes.length}, (_, k) => h('button', {id: 'r' + (m.heroes.length + k), class: 'place empty', onclick: () => { tab = 'team'; draw(); $('find').focus(); }}, '+ Герой')));
}
function tabs() {
  const t = {team: 'Состав', rotation: 'Ротация', gear: 'Сборка', detail: 'Разбор урона', search: 'Поиск'};
  return h('div', {class: 'tabs', role: 'tablist'}, Object.entries(t).map(([k, v]) => h('button', {role: 'tab', id: 'tab-' + k, 'aria-selected': String(tab === k), onclick: () => { tab = k; draw(); }}, v)));
}

// ---------------------------------------------------------------------------------------------
// Ротация

/** Кто сколько был на поле в каждом круге, по бою без случайности. */
function field() {
  const d = cur.result && cur.result.detail;
  if (!d) return null;
  const ends = [...d.closed.slice(0, 5), d.end], out = ends.map(() => []);
  const first = exits(cur.model.circles[0])[0];
  let at = 0, who = first && first.who;
  const add = (a, b, w) => { for (let i = 0; i < ends.length; i++) { const x = Math.max(a, i ? ends[i - 1] : 0), y = Math.min(b, ends[i]); if (y > x) out[i].push([w, y - x]); } };
  for (const e of d.line) if (e.swap) { add(at, e.f, who); at = e.f; who = e.swap; }
  add(at, d.end, who);
  return out.map((parts, i) => ({parts, len: ends[i] - (i ? ends[i - 1] : 0)}));
}
function chips(c, m) {
  return exits(c).map(e => h('div', {class: 'exit', style: color(e.who)},
    h('b', {}, e.who ? hero(e.who).name : 'ждать'),
    h('div', {class: 'acts'}, e.acts.map(a => { const [t, k] = e.plain ? [a, ''] : act(a, m); return h('span', {class: k, title: a}, t); }))));
}
function rotation() {
  const m = cur.model, f = field(), max = f ? Math.max(...f.map(x => x.len)) : 1;
  while (m.circles.length < 6) m.circles.push('');
  return h('div', {style: 'display:grid;gap:12px'},
    m.circles.map((c, i) => {
      const view = h('div', {class: 'exits'}, chips(c, m));
      const edit = open.has(i);
      return h('section', {class: 'circle'},
        h('header', {}, h('h3', {}, `Круг ${i + 1}`),
          f && f[i] && h('span', {class: 'dim num'}, dec(f[i].len / 60) + ' с'),
          i < 5 && c.trim() && h('button', {onclick: () => { for (let k = i + 1; k < 6; k++) m.circles[k] = c; changed(); }, title: 'Записать этот круг во все следующие'}, 'Повторить ниже'),
          h('button', {'aria-expanded': String(edit), onclick: () => { edit ? open.delete(i) : open.add(i); draw(); if (!edit) $('c' + i).focus(); }}, edit ? 'Готово' : 'Править')),
        c.trim() ? view : h('p', {class: 'dim'}, 'Круг пуст.'),
        edit && h('textarea', {id: 'c' + i, rows: 3, spellcheck: 'false', 'aria-label': `Круг ${i + 1}, запись gcsim`, value: c, oninput: e => { m.circles[i] = e.target.value.replace(/\n/g, ' '); view.replaceChildren(...chips(m.circles[i], m)); changed(false); }}),
        f && f[i] && h('div', {class: 'time', style: `width:${f[i].len / max * 100}%`, role: 'img', 'aria-label': 'Время на поле'}, f[i].parts.map(([w, n]) => h('i', {style: `${color(w)};flex:${n} 0 0`, title: `${hero(w).name}: ${dec(n / 60)} с`}))));
    }),
    h('p', {class: 'dim small'}, 'Полоса под кругом — кто сколько времени на поле. Она снята с боя, где задержка всегда средняя.'),
    h('details', {}, h('summary', {}, 'Как записывать круг'), h('div', {class: 'panel', style: 'margin-top:10px'},
      h('p', {}, 'Запись как в gcsim: ', h('code', {}, 'yaemiko skill, skill; danica burst; anastasya skill[hold=1], attack:3, burst'), '. Выходы — через точку с запятой, действия одного героя — через запятую.'),
      h('p', {}, h('code', {}, 'burst?'), ' — взрыв, только если готов. ', h('code', {}, 'attack:5'), ' — серия до н5. ', h('code', {}, 'dash'), ', ', h('code', {}, 'jump'), ', ', h('code', {}, 'walk'), ', ', h('code', {}, 'charge'), ' — рывок, прыжок, шаг, заряженная. ', h('code', {}, 'wait(20)'), ' — ждать 20 кадров.'),
      h('p', {}, m.heroes.length === 1 ? 'Герой один, и смен нет: круг — часть боя, где были и навык, и взрыв. Следующий начинается со следующего каста.' : 'Круг — часть боя, за которую каждый герой сделал хотя бы один каст. Если кастов не хватает, круги сольются и шести не наберётся.'),
      h('p', {}, 'Имена: ', m.heroes.map((x, i) => [i ? ', ' : '', h('code', {}, x.key), ` — ${hero(x.key).name}`]), '.'))));
}

// ---------------------------------------------------------------------------------------------
// Сборка

const mains = x => ['hp', 'atk', x.sands, x.goblet, x.circlet];
const cap = (x, i) => 2 * mains(x).filter(k => k !== meta.subs[i]).length;
function gear() {
  const pick = (id, label, cls, list, now, put) => h('label', {class: 'field ' + cls}, label, h('select', {id, onchange: e => { put(e.target.value); changed(); }},
    (list.some(o => o[0] === now) ? list : [[now, now], ...list]).map(([v, t]) => h('option', {value: v, selected: v === now}, t))));
  const stat = l => l.map(k => [k, STAT[k]]);
  const all = cur.model.heroes;
  return h('div', {class: 'heroes'}, all.map((x, n) => {
    const own = hero(x.key), arms = weapon(x.weapon), sum = x.free.reduce((a, b) => a + b), id = s => `h${n}-${s}`;
    // роллы, которым после смены основного стата нет места, освобождаются
    const main = k => v => { x[k] = v; x.free = x.free.map((r, i) => Math.min(r, cap(x, i))); };
    return h('section', {class: 'hero', style: color(x.key)},
      h('div', {class: 'who'}, choice(id('hero'), own.name, [ELEMENTS[own.element], own.class, own.rarity && own.rarity + '★'], 'Сменить героя', () => pickHero(n)),
        all.length > 1 && [h('button', {id: id('up'), 'aria-label': `${own.name}: на место раньше`, title: 'На место раньше', disabled: !n, onclick: () => move(n, n - 1)}, '↑'),
          h('button', {id: id('down'), 'aria-label': `${own.name}: на место позже`, title: 'На место позже', disabled: n === all.length - 1, onclick: () => move(n, n + 1)}, '↓')],
        h('button', {id: id('drop'), 'aria-label': `Убрать: ${own.name}`, title: 'Убрать из отряда', onclick: () => regroup(all.filter((_, i) => i !== n), {[x.key]: null})}, '×')),
      h('div', {class: 'grid'},
        pick(id('cons'), 'Созвездие', 's2', [0, 1, 2, 3, 4, 5, 6].map(k => [String(k), 'С' + k]), String(x.cons), v => { x.cons = +v; }),
        h('div', {class: 'field s4', style: 'display:grid;gap:4px;font-size:14px;color:var(--dim)'}, 'Таланты: атака, Е, Q', h('div', {style: 'display:grid;grid-template-columns:repeat(3,1fr);gap:8px;color:var(--ink);font-size:16px'}, x.talents.map((t, i) => h('input', {id: id('t' + i), type: 'number', min: 1, max: 10, value: t, 'aria-label': ['Атака', 'Навык', 'Взрыв'][i], onchange: e => { x.talents[i] = Math.max(1, Math.min(10, Math.round(+e.target.value) || 1)); changed(); }})))),
        h('div', {class: 'field s4'}, 'Оружие', choice(id('weapon'), arms ? arms.name : x.weapon, [arms && arms.rarity + '★'], 'Сменить оружие', () => pickWeapon(x))),
        pick(id('refine'), 'Ранг', 's2', [1, 2, 3, 4, 5].map(k => [String(k), 'R' + k]), String(x.refine), v => { x.refine = +v; }),
        h('div', {class: 'field ' + (x.sets.length === 1 ? 's4' : 's6')}, 'Сеты', choice(id('sets'), x.sets.length ? x.sets.map(t => setName(t.key) + (x.sets.length > 1 ? `, ${t.count} шт.` : '')).join(' + ') : 'без сета', [], 'Сменить сеты', () => pickSets(x))),
        x.sets.length === 1 && pick(id('count'), 'Предметов', 's2', [['4', '4'], ['2', '2']], String(x.sets[0].count), v => { x.sets[0].count = +v; }),
        pick(id('sands'), 'Пески', 's2', stat(meta.sands), x.sands, main('sands')),
        pick(id('goblet'), 'Кубок', 's2', stat(meta.goblet), x.goblet, main('goblet')),
        pick(id('circlet'), 'Корона', 's2', stat(meta.circlet), x.circlet, main('circlet'))),
      h('div', {}, h('p', {}, 'Свободные роллы: ', h('b', {class: sum === 20 ? '' : 'bad'}, `${sum} из 20`)), h('p', {class: 'dim small'}, 'Ещё по 2 ролла в каждой характеристике закреплены правилами KQMS.')),
      h('div', {class: 'subs'}, meta.subs.map((k, i) => h('div', {class: 'sub'}, h('span', {class: x.free[i] ? '' : 'zero'}, STAT[k]),
        h('button', {id: id(`${i}-`), 'aria-label': `${STAT[k]}: меньше`, disabled: !x.free[i], onclick: () => { x.free[i]--; changed(); }}, '−'),
        h('span', {class: 'num ' + (x.free[i] ? '' : 'zero')}, String(x.free[i])),
        h('button', {id: id(`${i}+`), 'aria-label': `${STAT[k]}: больше`, disabled: x.free[i] >= cap(x, i) || sum >= 20, onclick: () => { x.free[i]++; changed(); }}, '+')))));
  }), all.length < SLOTS && h('button', {id: 'add', class: 'hero more', onclick: () => { tab = 'team'; draw(); $('find').focus(); }}, '+ Добавить героя'));
}

/** Кнопка с выбранным: по нажатию открывает окно выбора. */
const choice = (id, name, facts, label, go) => h('button', {id, class: 'choice', type: 'button', title: label, 'aria-label': `${name}. ${label}`, onclick: go}, h('b', {}, name), h('span', {}, facts.filter(Boolean).join(' · ')));

const asHero = (x, busy) => ({key: x.key, name: x.name, en: x.en, group: x.element, color: x.key, detail: `${x.class} · ${x.rarity}★${busy ? ' · уже в отряде' : ''}`, disabled: busy});
const byName = (a, b) => a.name.localeCompare(b.name, 'ru');
const elements = () => Object.entries(ELEMENTS).filter(([k]) => meta.heroes.some(x => x.element === k));
/** Состав плитками: нажатие добавляет героя, второе — убирает. */
const find = {text: '', group: ''};
function squad() {
  const all = cur.model.heroes, keys = all.map(x => x.key), box = h('div', {class: 'tiles heroes-all'});
  const put = k => { if (keys.includes(k)) regroup(all.filter(x => x.key !== k), {[k]: null}); else if (keys.length < SLOTS) regroup([...all, build(k)], {}, k); else say('В отряде уже четверо: сначала уберите кого-нибудь.'); };
  const fill = () => {
    const q = find.text.trim().toLowerCase();
    const some = meta.heroes.filter(x => (!find.group || x.element === find.group) && (!q || [x.name, x.en, x.key].some(t => t.toLowerCase().includes(q)))).sort(byName);
    box.replaceChildren(...some.map(x => {
      const n = keys.indexOf(x.key), odd = n < 0 && !clash(keys) && clash([...keys, x.key]);
      return h('button', {id: 'p-' + x.key, 'data-key': x.key, class: 'tile pick', style: color(x.key), 'aria-pressed': String(n >= 0), title: odd || null, onclick: () => put(x.key)},
        h('strong', {}, h('i', {class: 'dot'}), x.name), n >= 0 && h('span', {class: 'num'}, String(n + 1)), h('small', {}, odd ? 'не посчитается: нет реакции' : `${ELEMENTS[x.element]} · ${x.class} · ${x.rarity}★`));
    }), ...some.length ? [] : [h('p', {class: 'dim'}, 'Никого не нашлось.')]);
  };
  const groups = h('div', {class: 'chips', role: 'group', 'aria-label': 'Стихия'}, [['', 'Все'], ...elements()].map(([k, t]) => h('button', {'aria-pressed': String(k === find.group), onclick: e => {
    find.group = k;
    for (const b of groups.children) b.setAttribute('aria-pressed', String(b === e.currentTarget));
    fill();
  }}, t)));
  fill();
  return h('div', {style: 'display:grid;gap:14px'}, h('div', {class: 'row'}, h('input', {id: 'find', type: 'search', placeholder: 'Поиск героя', 'aria-label': 'Поиск героя', value: find.text, oninput: e => { find.text = e.target.value; fill(); }}), groups), box,
    h('p', {class: 'dim small'}, 'Первый в отряде считается главным героем поля. Сборка каждого возьмётся из рекорда проекта, поменять её можно в «Сборке».'));
}
/** Место `n` отряда: сменить или убрать героя. */
function pickHero(n) {
  const all = cur.model.heroes, now = all[n].key, busy = all.map(x => x.key).filter(k => k !== now);
  picker({title: `Вместо: ${hero(now).name}`, groups: elements(), options: meta.heroes.map(x => { const o = asHero(x, busy.includes(x.key)); return !o.disabled && clash([...busy, x.key]) && !clash(busy) ? {...o, detail: o.detail + ' · нет реакции'} : o; }).sort(byName), selected: [now],
    note: 'Сборка возьмётся из рекорда проекта. ' + 'В ротации новый герой займёт выходы прежнего, а взрывы станут «если готов»: энергии может не хватить. Лучшую ротацию для нового отряда даст поиск. «Нет реакции» — с этим отрядом ананке героя не посчитает.',
    extra: ['Убрать из отряда', () => regroup(all.filter((_, i) => i !== n), {[now]: null})],
    done: ([k]) => { if (k !== now) regroup(all.map((x, i) => i === n ? build(k) : x), {[now]: k}); }});
}
const move = (a, b) => { const v = [...cur.model.heroes]; [v[a], v[b]] = [v[b], v[a]]; regroup(v, {}); };
/**
 * Новый состав отряда. Ротация идёт за ним: `turn` — кто кем заменён (`null` — убран), `add` — кто добавлен. Печати Анастасии
 * записаны номером места, поэтому номера пересчитываются. Если кто-то ушёл, энергия у остальных другая: обязательный взрыв мог бы
 * остановить бой, поэтому взрывы становятся «если готов». Круг с условиями или циклом не меняется.
 */
function regroup(next, turn, add) {
  const m = cur.model, was = m.heroes.map(x => x.key), now = next.map(x => x.key);
  const place = n => { const k = was[n - 1], to = k in turn ? turn[k] : k; return now.indexOf(to) + 1; };
  const mine = a => a.replace(/unseal=(\d+)/, (_, n) => 'unseal=' + place(+n));
  // чужому герою годятся только общие действия, без параметров прежнего
  const common = (k, v) => v.map(a => a.replace(/\[(hold|frames)=\d+\]/, '')).filter(a => !a.includes('[') && !a.startsWith('aim') && !(k === 'danica' && /^(charge|dash|jump|walk)/.test(a) || ['anastasya', 'faruzan'].includes(k) && a === 'charge'));
  const circle = c => {
    if (c.includes('{') || !c.trim()) return c;
    const out = [];
    for (const e of c.split(';').map(s => s.trim()).filter(Boolean)) {
      const i = e.indexOf(' '), name = i < 0 ? e : e.slice(0, i), key = meta.alias[name] || name, v = i < 0 ? [] : e.slice(i + 1).split(',').map(s => s.trim());
      if (e.startsWith('wait(') || !was.includes(key)) { out.push(e); continue; }
      const to = key in turn ? turn[key] : key;
      const acts = (!to ? [] : to === key ? v.map(mine).filter(a => !a.includes('unseal=0')) : common(to, v)).map(a => a === 'burst' && Object.keys(turn).length ? 'burst?' : a);
      if (acts.length) out.push(`${to} ${acts.join(', ')}`);
    }
    if (add) out.unshift(`${add} skill, burst?`);
    return out.join('; ');
  };
  m.circles = m.circles.map(circle);
  m.heroes = next;
  cur.result = null;
  changed();
}
function pickWeapon(x) {
  const type = hero(x.key).class;
  picker({title: 'Оружие: ' + type.toLowerCase(), selected: [x.weapon],
    options: meta.weapons.filter(w => w.class === type).sort((a, b) => b.rarity - a.rarity || byName(a, b)).map(w => ({key: w.key, name: w.name, en: w.en, detail: w.rarity + '★'})),
    done: ([k]) => { if (k !== x.weapon) { const w = weapon(k); Object.assign(x, {weapon: k, refine: w.refine, params: copy(w.params)}); changed(); } }});
}
function pickSets(x) {
  picker({title: 'Сеты артефактов', max: 2, note: 'Один сет — четыре предмета, два — по два. Можно и ни одного.', selected: x.sets.map(t => t.key),
    options: meta.sets.map(t => ({key: t.key, name: t.name, en: t.en})).sort(byName),
    done: v => { if (!same(v, x.sets.map(t => t.key))) { x.sets = v.map(key => ({key, count: v.length === 1 ? 4 : 2})); changed(); } }});
}

// ---------------------------------------------------------------------------------------------
// Разбор

let all = false;
function detail() {
  const r = cur.result, d = r && r.detail;
  if (!d) return h('p', {class: 'dim'}, cur.busy ? 'Считаю…' : 'Разбор появится, когда бой посчитается.');
  const top = Object.entries(d.heroes).sort((a, b) => b[1] - a[1]);
  const bar = (name, k, x, of, extra) => h('div', {class: 'bar', style: color(k)}, h('span', {}, name, extra && h('span', {class: 'dim small'}, ' ' + extra)), h('i', {style: `width:${x / of * 100}%`}), h('span', {class: 'num'}, pct(x, 1)));
  const hits = d.hits.filter(x => x.share >= .001), show = all ? hits : hits.slice(0, 12);
  const give = g => Object.entries(g || {}).map(([k, v]) => `${GIVE[k] || k} +${FLAT.includes(k) ? int(v) : pct(v)}`).join(', ');
  const buffs = d.buffs.filter(b => b.share > .02 && b.share < .99);
  const own = cur.model.heroes.map(x => x.key);
  return h('div', {style: 'display:grid;gap:16px'}, h('div', {class: 'halves'},
    h('section', {class: 'panel'}, h('h3', {}, 'Кто наносит урон'), top.map(([k, x]) => bar(hero(k).name, k, x, top[0][1])), h('h3', {style: 'margin-top:10px'}, 'Разброс между боями'), histogram(r.each)),
    h('section', {class: 'panel'}, h('h3', {}, 'Чем'), show.map(x => bar(x.abil, x.char, x.share, hits[0].share, `×${dec(x.count, x.count % 1 ? 1 : 0)}`)), hits.length > 12 && h('button', {onclick: () => { all = !all; draw(); }}, all ? 'Свернуть' : `Показать все ${hits.length}`))),
    h('section', {class: 'panel'}, h('h3', {}, 'Какие прибавки накрывают урон'),
      h('p', {class: 'dim small'}, `Доля урона, нанесённого под прибавкой: у отряда и у каждого героя. Среднее по ${d.rolls} боям. Те, что действуют всегда, не показаны.`),
      h('div', {class: 'scroll'}, h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, 'Прибавка'), h('th', {}, 'Отряд'), own.map(k => h('th', {}, hero(k).name)))),
        h('tbody', {}, buffs.map(b => h('tr', {}, h('td', {}, b.name || b.id, h('div', {class: 'dim small'}, give(b.give), b.name && h('span', {}, `, ${b.id}`))), h('td', {class: 'num'}, h('b', {}, pct(b.share))), own.map(k => h('td', {class: 'num' + (b.by[k] ? '' : ' dim')}, b.by[k] ? pct(b.by[k]) : '—')))))))));
}
function histogram(v) {
  const N = 24, a = Math.min(...v), b = Math.max(...v), w = (b - a) / N || 1, n = Array(N).fill(0);
  for (const x of v) n[Math.min(N - 1, Math.floor((x - a) / w))]++;
  const m = Math.max(...n), box = h('div', {}, h('div', {style: 'display:flex;gap:2px;align-items:flex-end;height:90px', role: 'img', 'aria-label': `DPS боёв от ${int(a)} до ${int(b)}`}, n.map((k, i) => h('i', {title: `${int(a + i * w)}–${int(a + (i + 1) * w)}: боёв ${k}`, style: `flex:1;height:${k / m * 100}%;min-height:${k ? 2 : 0}px;background:var(--act);border-radius:3px 3px 0 0`}))));
  box.append(h('div', {class: 'dim small num', style: 'display:flex;justify-content:space-between;border-top:1px solid var(--line);padding-top:4px'}, h('span', {}, int(a)), h('span', {}, int(b))));
  return box;
}

// ---------------------------------------------------------------------------------------------
// Поиск

const form = {minutes: '5', gear: true, scratch: true, carry: null};
/** Кто дольше всех на поле; без боя — неизвестно. */
function longest() {
  const f = field(), t = {};
  if (!f) return '';
  f.forEach(c => c.parts.forEach(([w, n]) => { t[w] = (t[w] || 0) + n; }));
  return Object.entries(t).sort((a, b) => b[1] - a[1])[0][0];
}
function search() {
  // ротация, которая этому отряду не подходит, поиску не помощник: он начнёт с нуля
  const m = cur.model, empty = !!trouble({...m, heroes: m.heroes.map(x => ({...x, free: [20]}))}), into = empty && cur.mine && !!trouble(cur.base), carry = form.carry && (form.carry === 'any' || m.heroes.some(x => x.key === form.carry)) ? form.carry : longest() || (empty && m.heroes.length ? m.heroes[0].key : 'any');
  const start = guard(async () => {
    const no = m.heroes.length ? clash(m.heroes.map(x => x.key)) : 'В отряде никого нет.';
    if (no) throw new Error(no);
    const busy = m.heroes.find(x => x.free.reduce((a, b) => a + b) !== 20);
    if (busy) throw new Error(`${hero(busy.key).name}: свободных роллов должно быть 20.`);
    const c = cur;
    // найденное ляжет в этот же файл, поэтому правки отряда — туда же
    if (into && !same(c.model, c.base)) { await store(c.id, c.name, m, null); c.base = copy(m); setDraft(c.id, null); await load(); }
    job = await call('/api/job/start', {model: {...m, circles: empty ? [] : m.circles}, name: into ? cur.name : `${hero(carry === 'any' ? m.heroes[0].key : carry).name}: поиск${m.dry ? ' без энергии' : ''}`, into: into ? cur.id : null, minutes: +form.minutes, gear: form.gear, scratch: form.scratch || empty, carry: carry === 'any' ? null : carry, lag: cur.lag});
    sessionStorage.setItem('search', cur.id);
    draw();
    watch();
  });
  const go = job && job.running;
  const box = h('section', {class: 'panel'}, h('h3', {}, 'Найти ротацию лучше'),
    h('p', {class: 'dim'}, 'Поиск берёт этот отряд, сборку и условия сверху. ' + (into ? 'Найденная ротация запишется прямо сюда.' : 'Найденное записывается в «Мои отряды», этот вариант не меняется.')),
    h('div', {class: 'grid'},
      h('label', {class: 'field s3'}, 'Время', h('select', {id: 'minutes', onchange: e => { form.minutes = e.target.value; }}, [['1', '1 минута'], ['5', '5 минут'], ['15', '15 минут'], ['30', '30 минут'], ['60', '1 час'], ['180', '3 часа']].map(([v, t]) => h('option', {value: v, selected: v === form.minutes}, t)))),
      h('label', {class: 'field s3'}, 'Главный герой на поле', h('select', {id: 'carry', onchange: e => { form.carry = e.target.value; }}, [['any', 'попробовать всех'], ...m.heroes.map(x => [x.key, hero(x.key).name])].map(([v, t]) => h('option', {value: v, selected: v === carry}, t))))),
    h('label', {class: 'check'}, h('input', {id: 'gear', type: 'checkbox', checked: form.gear, onchange: e => { form.gear = e.target.checked; }}), 'Подбирать и артефакты'),
    h('label', {class: 'check'}, h('input', {id: 'scratch', type: 'checkbox', checked: form.scratch || empty, disabled: empty, onchange: e => { form.scratch = e.target.checked; }}), 'Искать и с нуля, а не только от нынешней ротации'),
    h('p', {class: 'dim small'}, 'Оружие и сеты поиск не меняет. С нуля хороший ответ обычно находится за 5–15 минут.'),
    h('div', {class: 'row'}, h('button', {class: 'main', disabled: go, onclick: start}, go ? 'Поиск уже идёт' : 'Начать поиск')));
  return h('div', {class: 'halves'}, box, h('section', {class: 'panel', id: 'progress', hidden: !job || !job.name}, progress()));
}
function progress() {
  const j = job;
  if (!j || !j.name) return [];
  const total = j.minutes * 60, clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
  const gain = j.start && j.best ? j.best.mean / j.start.mean - 1 : null;
  return [h('h3', {}, j.name), h('div', {class: 'track'}, h('i', {style: `width:${Math.min(100, j.elapsed / total * 100)}%`})),
    h('p', {class: 'num'}, `${clock(j.elapsed)} из ${clock(total)}`, j.running ? (j.elapsed > total ? `, время вышло, заканчиваю: ${j.step}` : `, ${j.step}`) : `, ${j.end}`),
    j.best && h('p', {}, h('b', {class: 'num', style: 'font-size:28px'}, int(j.best.mean)), ' DPS', gain != null && h('span', {class: gain > 0 ? 'good' : 'dim'}, gain > 0 ? `, +${dec(gain * 100, 2)} % к началу` : ', пока не лучше начала')),
    j.points.length > 1 && steps(j.points, Math.max(j.elapsed, 1)),
    h('div', {class: 'row'}, j.saved && h('button', {class: j.running ? '' : 'main', onclick: () => { tab = 'rotation'; load().then(() => go(j.saved)); }}, 'Открыть найденное'), j.running && h('button', {onclick: stop}, 'Остановить')),
    h('details', {open: true}, h('summary', {}, 'Журнал'), h('pre', {class: 'log'}, j.log.slice(-60).join('\n')))];
}
const stop = guard(async () => { job = await call('/api/job/stop', {}); drawJob(); });
/** Лучший DPS по времени: ступеньки. */
function steps(p, end) {
  const W = 420, H = 110, lo = Math.min(...p.map(x => x[1])), hi = Math.max(...p.map(x => x[1])), X = t => t / end * W, Y = v => H - 22 - (v - lo) / (hi - lo || 1) * (H - 44);
  const d = p.map((x, i) => (i ? `H${X(x[0]).toFixed(1)}V` : `M${X(x[0]).toFixed(1)},`) + Y(x[1]).toFixed(1)).join('') + `H${W}`;
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  s.setAttribute('viewBox', `0 0 ${W} ${H}`); s.setAttribute('role', 'img'); s.setAttribute('aria-label', `Лучший DPS рос с ${int(lo)} до ${int(hi)}`);
  const add = (t, a, txt) => { const e = document.createElementNS('http://www.w3.org/2000/svg', t); for (const k in a) e.setAttribute(k, a[k]); if (txt) e.textContent = txt; s.append(e); };
  add('path', {d, fill: 'none', stroke: 'var(--act)', 'stroke-width': 2.5, 'stroke-linejoin': 'round'});
  add('text', {x: 0, y: H - 4}, int(lo)); add('text', {x: W, y: 14, 'text-anchor': 'end'}, int(hi));
  return s;
}
let watching = false, savedSeen = null;
async function watch() {
  if (watching) return;
  watching = true;
  let lost = 0;
  while (true) {
    try { job = await call('/api/job'); lost = 0; } catch (e) { if (++lost === 3) say(e.message); }
    drawJob();
    const mark = job && job.saved && job.saved + (job.best ? job.best.mean : '');
    if (mark && mark !== savedSeen) {
      savedSeen = mark;
      // открытый вариант без ротации, в который пишет поиск, показывает её сразу
      load().then(() => { if (cur && cur.id === job.saved && !draft(cur.id) && trouble(cur.model)) show(cur.id); }).catch(() => {});
    }
    if (!job || !job.running) break;
    await new Promise(r => setTimeout(r, 1000));
  }
  watching = false;
  if (tab === 'search') draw();
}
function drawJob() {
  const p = $('progress'), log = p && p.querySelector('.log'), low = !log || log.scrollTop + log.clientHeight > log.scrollHeight - 30, was = log && log.scrollTop, shut = p && p.querySelector('details') && !p.querySelector('details').open;
  if (p) {
    p.hidden = !job || !job.name;
    p.replaceChildren(...progress().filter(Boolean));
    if (shut) p.querySelector('details').open = false;
    const l = p.querySelector('.log');
    if (l) l.scrollTop = low ? l.scrollHeight : was;
  }
  const b = $('job');
  b.hidden = !job || !job.running || !!cur && tab === 'search';
  if (!b.hidden) b.replaceChildren(h('span', {}, `Идёт поиск: ${job.step}`, job.best && h('b', {class: 'num'}, `, ${int(job.best.mean)}`)), h('button', {onclick: () => { const id = cur ? cur.id : job.saved || sessionStorage.getItem('search') || items[0].id; tab = 'search'; go(id); }}, 'Открыть'));
}

// ---------------------------------------------------------------------------------------------
// Окна

function dialog(...kids) {
  const d = $('dialog');
  d.replaceChildren(...kids);
  d.onclick = e => { if (e.target === d) close(); };
  d.showModal();
  return d;
}
const close = () => $('dialog').close();
function ask(text, label, value, done) {
  dialog(h('form', {method: 'dialog', onsubmit: e => { e.preventDefault(); const v = $('ask').value.trim(); if (v) { close(); done(v); } }}, h('h3', {}, text),
    h('label', {class: 'field'}, label, h('input', {id: 'ask', value, maxlength: 120, autofocus: true})),
    h('div', {class: 'row'}, h('button', {class: 'main'}, 'Сохранить'), h('button', {type: 'button', onclick: close}, 'Отмена'))));
  $('ask').select();
}
const saveAs = () => ask('Сохранить в «Мои отряды»', 'Название', cur.mine ? cur.name + ', копия' : cur.name.replace(/: рекорд.*/, ': мой вариант'), name => save(true, name));
const rename = () => ask('Переименовать', 'Название', cur.name, guard(async name => {
  await call('/api/save', {id: cur.id, name, model: cur.base, rating: items.find(e => e.id === cur.id).rating});
  await load();
  cur.name = document.title = name;
  drawHead();
}));
function remove() {
  dialog(h('div', {}, h('h3', {}, `Удалить «${cur.name}»?`), h('p', {}, 'Файл переедет в папку saved\\trash, оттуда его можно вернуть.'),
    h('div', {class: 'row'}, h('button', {class: 'main', onclick: guard(async () => { close(); await call('/api/remove', {id: cur.id}); setDraft(cur.id, null); await load(); go(); })}, 'Удалить'), h('button', {onclick: close}, 'Отмена'))));
}
const showText = guard(async () => {
  const {text} = await call('/api/text', cur.model.circles.every(c => c.trim()) ? cur.model : {...cur.model, circles: []});
  dialog(h('div', {}, h('h3', {}, 'Конфиг gcsim'), h('p', {class: 'dim small'}, 'Случайной задержки в нём нет: её добавляет сама оценка. В gcsim DPS поэтому выйдет другим.'),
    h('textarea', {id: 'text', rows: 18, readonly: true, value: text}),
    h('div', {class: 'row'}, h('button', {class: 'main', onclick: guard(async () => { try { await navigator.clipboard.writeText(text); } catch { $('text').select(); document.execCommand('copy'); } say('Скопировано'); })}, 'Скопировать'), h('button', {onclick: close}, 'Закрыть'))));
});
function importText() {
  dialog(h('div', {}, h('h3', {}, 'Открыть конфиг gcsim'), h('p', {class: 'dim small'}, 'От одного до четырёх героев, артефакты по KQMS. Циклы и функции развернутся в шесть кругов.'),
    h('textarea', {id: 'text', rows: 16, spellcheck: 'false', placeholder: 'yae char lvl=90/90 cons=0 talent=10,10,10; …'}),
    h('p', {id: 'why', class: 'bad'}),
    h('div', {class: 'row'}, h('button', {class: 'main', onclick: async () => {
      try {
        const model = await call('/api/parse', {text: $('text').value});
        const v = await call('/api/save', {name: hero(model.heroes[0].key).name + ': из конфига', model});
        close(); await load(); tab = 'rotation'; go(v.id);
      } catch (e) { $('why').textContent = e.message; }
    }}, 'Открыть'), h('button', {onclick: close}, 'Отмена'))));
}
/** Сборка героя для нового отряда: из рекорда, где он есть. */
function build(k) {
  const e = items.filter(x => !x.mine && !x.dry).flatMap(x => x.model.heroes).find(x => x.key === k);
  if (e) return copy(e);
  const w = meta.weapons.find(x => x.class === hero(k).class);
  return {key: k, cons: 0, talents: [10, 10, 10], weapon: w.key, refine: w.refine, params: copy(w.params), sets: [{key: meta.sets[0].key, count: 4}], sands: 'atk%', goblet: 'atk%', circlet: 'cd', free: [0, 0, 0, 2, 0, 0, 0, 0, 10, 8]};
}
/**
 * Окно выбора из giplest: поиск по русскому, английскому имени и ключу gcsim, отбор по группам. `max` = 1 — нажатие выбирает и
 * закрывает, больше — выбрать несколько и подтвердить; `extra` — ещё одна кнопка: подпись и дело.
 */
function picker({title, options, groups, selected, max = 1, note, extra, done}) {
  let group = '', got = [...selected];
  const finish = v => { close(); done(v); };
  const search = h('input', {type: 'search', placeholder: 'Поиск', 'aria-label': 'Поиск', oninput: () => fill()});
  const chips = groups && h('div', {class: 'chips', role: 'group', 'aria-label': 'Отбор'}, [['', 'Все'], ...groups].map(([k, t]) => h('button', {type: 'button', 'aria-pressed': String(!k), onclick: e => {
    group = k;
    for (const b of chips.children) b.setAttribute('aria-pressed', String(b === e.currentTarget));
    fill();
  }}, t)));
  const list = h('ul', {class: 'options'}), state = h('span', {class: 'dim small', 'aria-live': 'polite'});
  const ready = h('button', {class: 'main', type: 'button', onclick: () => finish(got)}, 'Готово');
  const name = k => (options.find(o => o.key === k) || {name: k}).name;
  const mark = () => {
    for (const b of list.querySelectorAll('button')) b.setAttribute('aria-pressed', String(got.includes(b.dataset.key)));
    state.textContent = got.length ? `${got.map(name).join(', ')}: ${got.length} из ${max}` : `Выбрано 0 из ${max}`;
  };
  const choose = k => {
    if (max === 1) return finish([k]);
    if (got.includes(k)) got = got.filter(x => x !== k); else if (got.length < max) got.push(k); else { state.textContent = `Уже выбрано ${max}: сначала снимите лишнее.`; return; }
    mark();
  };
  const fill = () => {
    const q = search.value.trim().toLowerCase();
    const some = options.filter(o => (!group || o.group === group) && (!q || [o.name, o.en, o.key].some(t => t.toLowerCase().includes(q))));
    list.replaceChildren(...some.map(o => h('li', {}, h('button', {type: 'button', 'data-key': o.key, disabled: o.disabled, onclick: () => choose(o.key)}, o.color && h('i', {class: 'dot', style: color(o.color)}), h('span', {}, o.name), o.detail && h('small', {}, o.detail)))),
      ...some.length ? [] : [h('li', {class: 'dim'}, 'Ничего не нашлось.')]);
    mark();
  };
  fill();
  dialog(h('div', {class: 'picker'}, h('div', {class: 'top'}, h('h3', {}, title), h('button', {type: 'button', class: 'quiet', 'aria-label': 'Закрыть', onclick: close}, '×')),
    search, chips, note && h('p', {class: 'dim small'}, note), list,
    max > 1 && h('div', {class: 'row'}, ready, h('button', {type: 'button', onclick: () => { got = []; mark(); }}, 'Очистить'), state),
    extra && h('div', {class: 'row'}, h('button', {type: 'button', id: 'extra', onclick: () => { close(); extra[1](); }}, extra[0]))));
  search.focus();
}

addEventListener('hashchange', route);
guard(async () => {
  try {
    meta = await call('/api/meta');
    heroes = Object.fromEntries(meta.heroes.map(x => [x.key, x]));
    await load();
    route();
    watch();
  } catch (e) {
    $('main').replaceChildren(h('h2', {}, 'Не загрузилось'), h('p', {}, e.message));
  }
})();
