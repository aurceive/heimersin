'use strict';
// The fight timeline: the whole fight on one line that scrolls, with a strip of its rounds above. One block for the teams of the
// Base and for own teams. What lies under it is in fight.js. Loaded before base.js and uses its pieces when called.

const fights = new Map();
/** A traced fight: who pressed what and dealt how much damage. The server runs it once per variant. */
function fight(m, lag = [0, 10]) {
  const key = JSON.stringify([m, lag]);
  if (!fights.has(key)) {
    const p = call('/api/eval', {items: [m], lag, rolls: 24, detail: true}).then(([x]) => { if (x.error) throw new Error(x.error); return x.detail; });
    p.catch(() => fights.delete(key));
    fights.set(key, p);
  }
  return fights.get(key);
}
const KEYS = {skill: ['E', 'Skill'], burst: ['Q', 'Burst'], attack: ['N', 'Normal attacks'], charge: ['C', 'Charged attack'], dash: ['D', 'Dash'], jump: ['J', 'Jump'], walk: ['W', 'Walk'], high_plunge: ['P', 'Plunge'], aim: ['A', 'Aimed shot']};
function keyName(e) {
  const p = e.params || {}, [t, n] = (KEYS[e.action] || [e.action, e.action]).map(x => T(x));
  return e.action !== 'skill' ? [t, n] : p.unseal ? [t + p.unseal, T('Skill, seal {0}', p.unseal)] : p.hold ? ['E↓', T('Hold skill')] : [t, n];
}
/** Actions by round: [{len, acts: [{who, t, name, a, b, n}]}]; consecutive attacks form one block. */
function roundSpans(d) {
  const ends = d.closed.length >= 6 ? d.closed.slice(0, 6) : [...d.closed, d.end], ev = d.line.filter(e => e.swap || e.action && !e.auto);
  return ends.map((to, i) => {
    const from = i ? ends[i - 1] : 0, acts = [];
    ev.forEach((e, j) => {
      if (!e.action || e.action === 'wait' || e.f < from || e.f >= to) return;
      const a = e.f - from, b = Math.min(ev[j + 1]?.f ?? to, to) - from, [t, name] = keyName(e), last = acts.at(-1);
      if (e.action === 'attack' && last?.t === t && last.who === e.char && last.b === a) { last.b = b; last.n++; } else acts.push({who: e.char, kind: e.action, t, name, a, b, n: 1, light: ['dash', 'jump', 'walk'].includes(e.action)});
    });
    return {len: to - from, acts};
  });
}
/** Equal rounds in a row share one text, such as 2–6. */
function sameRounds(rounds) {
  const out = [];
  rounds.forEach((c, i) => { const l = out.at(-1); if (l && rounds[l.from] === c) l.to = i; else out.push({from: i, to: i}); });
  return out;
}
/** How the skills and bursts of a played round differ from those of another, in words; empty if they do not. */
function roundGap(a, b) {
  const casts = r => r.acts.filter(x => x.kind === 'skill' || x.kind === 'burst'), of = (r, who, kind) => casts(r).filter(x => x.who === who && x.kind === kind), out = [];
  for (const who of new Set([...casts(b), ...casts(a)].map(x => x.who))) for (const [kind, some, none, count] of [['burst', '{0} bursts', '{0} does not burst', '{0}: bursts {1}, not {2}'], ['skill', '{0} uses a skill', '{0} uses no skill', '{0}: skills {1}, not {2}']]) {
    const x = of(a, who, kind), y = of(b, who, kind), name = character(who).name, keys = v => v.map(z => z.t).sort().join(' ');
    if (x.length !== y.length) out.push(!y.length ? T(some, name) : !x.length ? T(none, name) : T(count, name, x.length, y.length));
    else if (keys(x) !== keys(y)) out.push(T('{0}: {1}, not {2}', name, keys(x), keys(y)));
  }
  const order = r => casts(r).map(x => x.who + x.t).join();
  return out.length ? out : order(a) !== order(b) ? [T('skills and bursts in another order')] : [];
}

const SCALES = [['one', 'Round'], ['two', 'Two rounds'], ['all', 'Whole fight']];
/** What is in view: the round (from 0), how far into it, a share of its length, and the scale. It outlives a new calculation of the same team. */
const sight = {team: '', round: 1, off: 0, scale: 'one'};
const LEAD = 6; // points of the round before that stay in view

/** The variant's rotation: the timeline and damage shares. */
function score(m, mean, href, lag) {
  const box = h('div', {class: 'stack', 'aria-busy': 'true'}, h('div', {class: 'wait tall'}, T('Calculating the fight…')));
  fight(m, lag).then(d => box.replaceWith(timeline(m, d, mean, href, () => call('/api/eval', {items: [m], lag: lag || [0, 10], rolls: 300, detail: false}).then(([x]) => { if (x.error) throw new Error(x.error); return x.each; })))).catch(e => { box.removeAttribute('aria-busy'); box.replaceChildren(empty(T('The fight was not calculated: {0}', e.message))); });
  return box;
}
/** The same for a fight already played. `href(key)` is where a share leads. */
function timeline(m, d, mean, href, each, brief = false) {
  const keys = m.characters.map(x => x.key), team = [...keys].sort().join(), sec = f => point((f / 60).toFixed(1));
  if (sight.team !== team) Object.assign(sight, {team, round: 1, off: 0});
  const list = roundSpans(d), starts = list.map((_, i) => list.slice(0, i).reduce((a, x) => a + x.len, 0)), end = starts.at(-1) + list.at(-1).len, pc = f => f / end * 100;
  const main = Math.min(1, list.length - 1), gaps = list.map((r, i) => i === main ? [] : roundGap(r, list[main]));
  if (sight.round >= list.length) Object.assign(sight, {round: list.length - 1, off: 0});
  const first = k => list[main].acts.find(x => x.who === k)?.a ?? 1e9, order = [...keys].sort((a, b) => first(a) - first(b));

  // the strip: every round, the damage over the fight and what part of it is in view
  const frame = h('i', {class: 'in-view'}), rounds = list.map((r, i) => h('button', {type: 'button', style: `left:${pc(starts[i])}%;width:${pc(r.len)}%`, title: gaps[i].length ? T('Differs from round {0}: {1}', main + 1, gaps[i].join('; ')) : null, 'aria-label': T('Round {0}', i + 1) + (gaps[i].length ? '. ' + T('Differs from round {0}: {1}', main + 1, gaps[i].join('; ')) : ''), onclick: () => { Object.assign(sight, {round: i, off: 0}); place(); seen(); }}, i + 1, gaps[i].length > 0 && h('span', {class: 'differs'})));
  const strip = h('div', {class: 'fight-strip'}, h('span', {class: 'name'}, h('b', {}, T('Whole fight'))), h('div', {class: 'overview', role: 'group', 'aria-label': T('Rounds')}, d.ribbon && skyline(d.ribbon.hits, end), frame, rounds));

  const block = (x, i) => {
    const a = starts[i] + x.a, b = starts[i] + x.b, e = h('span', {class: x.light && 'light', style: `left:${pc(a)}%;width:${pc(b - a)}%`, title: `${x.name}${x.n > 1 ? ' ×' + x.n : ''}, ${sec(a)}–${sec(b)} ${T('s')}`});
    letters.push({e, len: b - a, text: x.t + (x.n > 1 ? x.n : '')});
    return e;
  };
  const letters = [], ticks = Array.from({length: Math.ceil(end / 300)}, (_, i) => h('em', {style: `left:${pc(i * 300)}%`}, `${i * 5} ${T('s')}`));
  const lane = k => h('div', {class: 'lane', style: tint(k, keys)}, h('span', {class: 'name'}, face(k, 'round'), h('b', {}, character(k).name)), h('div', {class: 'track'}, list.map((r, i) => r.acts.filter(x => x.who === k).map(x => block(x, i)))));
  const mark = h('b', {hidden: true}), dealt = h('div', {class: 'stretch-told num', role: 'status'}), ruler = d.ribbon && stretch(m, d.ribbon, end, mark, dealt);
  const extra = h('div', {class: 'extra'}), after = h('div', {class: 'stack'}), told = h('span', {class: 'dim num', role: 'status'});
  const inner = h('div', {class: 'fight-line', style: `--s:${pc(300)}%`}, h('div', {class: 'lane axis'}, h('span', {class: 'name'}), h('div', {class: 'track'}, ticks, ruler)), order.map(lane), extra, h('div', {class: 'borders', 'aria-hidden': 'true'}, starts.slice(1).map(f => h('i', {style: `left:${pc(f)}%`})), mark));
  const scroll = h('div', {class: 'fight-scroll', tabindex: '0', role: 'group', 'aria-label': T('Fight timeline'), onscroll: () => { cut(); moved(); }, onkeydown: e => { const to = {Home: 0, End: scroll.scrollWidth}[e.key]; if (to !== undefined && !e.ctrlKey && !e.metaKey) { e.preventDefault(); scroll.scrollLeft = to; } }}, inner);

  let speed = 0, wide = 0, shown = -1; // points in a frame, points for the lanes, the round the texts are about
  const names = () => inner.querySelector('.name').offsetWidth;
  /** Give the fight its width for the scale. */
  const lay = () => {
    wide = scroll.clientWidth - names();
    if (wide <= 0) return;
    const usual = Math.max(...list.slice(main).map(r => r.len)), one = Math.max(.5, (wide - LEAD) / usual);
    speed = {one, two: one / 2, all: wide / end}[sight.scale];
    inner.style.setProperty('--w', speed * end + 'px');
    // room after the last round, so that it can stand at the left edge like the others
    inner.style.setProperty('--tail', sight.scale === 'all' ? '0px' : Math.max(0, wide - LEAD - (end - starts.at(-1)) * speed) + 'px');
    for (const x of letters) {
      const room = x.len * speed, n = x.text.length;
      x.e.textContent = room > 4 + 6 * n ? x.text : '';
      x.e.classList.toggle('narrow', room <= 7 + 8 * n);
    }
    const step = [1, 2, 3, 6, 12].find(n => n * 300 * speed > 54) || 24;
    ticks.forEach((e, i) => { e.hidden = i % step > 0; });
    place();
    cut();
    seen();
  };
  /** A time cut by the edge would read as another time. */
  const cut = () => ticks.forEach((e, i) => { const x = i * 300 * speed - scroll.scrollLeft; e.style.visibility = x < -4 || x > wide - 44 ? 'hidden' : ''; });
  const place = () => { scroll.scrollLeft = sight.scale === 'all' ? 0 : (starts[sight.round] + sight.off * list[sight.round].len) * speed - (sight.off ? 0 : LEAD); };
  /** The user scrolled: the round in view is the first one seen for the most part. */
  const moved = () => {
    if (!speed || !box.isConnected || sight.scale === 'all') return;
    const from = scroll.scrollLeft / speed, to = from + wide / speed, part = i => Math.min(.6, (Math.min(to, starts[i] + list[i].len) - Math.max(from, starts[i])) / list[i].len);
    const now = list.map((_, i) => i).reduce((a, i) => part(i) > part(a) ? i : a, 0), aligned = Math.abs(scroll.scrollLeft - Math.max(0, starts[now] * speed - LEAD)) < 2;
    Object.assign(sight, {round: now, off: aligned ? 0 : (from - starts[now]) / list[now].len});
    seen();
  };
  const seen = () => {
    const i = sight.round, all = sight.scale === 'all', a = all ? starts[i] : Math.max(0, scroll.scrollLeft / speed), b = all ? a + list[i].len : Math.min(end, a + wide / speed);
    frame.style.cssText = `left:${pc(a)}%;width:${pc(b - a)}%`;
    tell();
    if (shown === i) return;
    shown = i;
    rounds.forEach((e, n) => e.setAttribute('aria-current', String(n === i)));
    details();
  };
  /** What the screen shows, in words: a round, two or all of them, how long that is and its DPS. */
  const tell = () => {
    const [a, b] = {one: [sight.round, sight.round], two: [sight.round, Math.min(list.length - 1, sight.round + 1)], all: [0, list.length - 1]}[sight.scale], from = starts[a], to = starts[b] + list[b].len;
    const name = sight.scale === 'all' ? T('Whole fight') : a === b ? T('Round {0}', a + 1) : T('Rounds {0}', spanList([a + 1, b + 1])), sum = d.ribbon?.hits.reduce((s, [f, , , v]) => f >= from && f < to ? s + v : s, 0);
    const text = [name, `${sec(to - from)} ${T('s')}`, d.ribbon && T('{0} DPS in this fight', int(sum / (to - from) * 60))].filter(Boolean).join(' · ');
    if (told.textContent !== text) told.textContent = text;
  };
  const details = () => {
    more.textContent = deep ? T('Hide damage and bonuses of round {0}', shown + 1) : T('Show damage and bonuses of round {0}', shown + 1);
    const x = !brief && deep && d.ribbon && roundRows(m, d, shown, starts[shown], list[shown].len, end), at = scroll.scrollLeft;
    extra.replaceChildren(...x ? x.rows.flat(9).filter(Boolean) : []);
    after.replaceChildren(...x ? x.after.flat(9).filter(Boolean) : []);
    after.hidden = !x;
    for (const b of after.querySelectorAll('[data-keep]')) b.addEventListener('click', () => { const k = b.dataset.keep; details(); after.querySelector(`[data-keep="${k}"]`)?.focus(); });
    scroll.scrollLeft = at;
  };

  const scales = SCALES.map(([k, name]) => h('button', {type: 'button', 'aria-pressed': String(sight.scale === k), onclick: e => { sight.scale = k; sight.off = 0; for (const b of scales) b.setAttribute('aria-pressed', String(b === e.currentTarget)); lay(); }}, T(name)));
  const same = new Map(); // what differs, and in which rounds
  gaps.forEach((g, i) => { const text = g.join(', '); if (text) same.set(text, [...same.get(text) || [], i + 1]); });
  const more = h('button', {type: 'button', class: 'deep', 'aria-expanded': String(deep), onclick: () => { deep = !deep; more.setAttribute('aria-expanded', String(deep)); details(); }});
  const box = h('div', {class: 'stack fight'},
    h('div', {class: 'row spread'}, h('div', {class: 'seg', role: 'group', 'aria-label': T('Scale')}, scales), told),
    h('div', {class: 'lanes'}, strip, scroll),
    d.ribbon && dealt,
    list.length < 6 && h('p', {class: 'note'}, T('The fight stopped in round {0}.', list.length)),
    same.size > 0 && h('p', {class: 'gaps-told small'}, h('span', {class: 'differs'}), h('span', {class: 'dim'}, T('Different from round {0}', main + 1)), [...same].map(([text, v]) => h('span', {}, h('b', {}, v.length > 1 ? T('rounds {0}:', spanList(v)) : T('round {0}:', v[0])), ' ' + text))),
    !brief && [after, h('p', {class: 'dim small'}, T('E is a skill, E↓ a held skill, Q a burst, N5 five normal attacks, C a charged attack, D a dash, J a jump, W a walk. Times assume an average input delay.')),
      h('div', {}, more),
      h('div', {class: 'shares'}, m.characters.map(x => { const v = d.characters[x.key] || 0; return h(href ? 'a' : 'div', {class: 'share', href: href && href(x.key), style: tint(x.key, keys)}, face(x.key, 'round'), h('span', {}, h('b', {}, character(x.key).name), h('span', {class: 'dim small'}, T('C{0}, {1}', x.cons, weapon(x.weapon).name))), h('span', {class: 'num right'}, mean != null && h('b', {}, int(mean * v)), h('span', {class: 'dim small'}, pct(v))), h('u', {}, h('i', {style: `width:${v * 100}%`}))); })),
      fightSections(m, d, each)]);
  new ResizeObserver(lay).observe(scroll);
  return box;
}
/** Drag along the time to see what is dealt in that stretch and by whom. `mark` is drawn over the lanes, the numbers go to `told`. */
function stretch(m, R, end, mark, told) {
  const box = h('div', {class: 'ruler', title: T('Drag along the time to see the DPS of a stretch')}), hint = () => told.replaceChildren(h('span', {class: 'dim small'}, T('Drag along the time to see the DPS of a stretch')));
  let a = null;
  const where = e => { const r = box.getBoundingClientRect(); return Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * end; };
  const clear = () => { mark.hidden = true; hint(); };
  const show = b => {
    const [f, t] = [Math.min(a, b), Math.max(a, b)], by = {}, s = (t - f) / 60;
    if (s < .1) return clear();
    for (const [n, c, , v] of R.hits) if (n >= f && n < t) by[R.chars[c]] = (by[R.chars[c]] || 0) + v;
    const sum = Object.values(by).reduce((p, q) => p + q, 0), sec = x => point((x / 60).toFixed(1));
    mark.hidden = false;
    mark.style.cssText = `left:${f / end * 100}%;width:${(t - f) / end * 100}%`;
    told.replaceChildren(h('b', {}, T('{0} DPS in this fight', int(sum / s))), h('span', {class: 'dim'}, `${sec(f)}–${sec(t)} ${T('s')} · ${int(sum)}`), ...m.characters.filter(z => by[z.key]).map(z => h('span', {class: 'row tight'}, face(z.key, 'round'), pct(by[z.key] / sum))), tool('close', T('Clear the stretch'), clear));
  };
  box.addEventListener('pointerdown', e => { a = where(e); clear(); box.setPointerCapture(e.pointerId); e.preventDefault(); });
  box.addEventListener('pointermove', e => { if (a !== null && box.hasPointerCapture(e.pointerId)) show(where(e)); });
  for (const n of ['pointerup', 'pointercancel']) box.addEventListener(n, () => { a = null; });
  hint();
  return box;
}
/** Numbers as people write them: 3–6 and 2, 4. */
function spanList(v) {
  const out = [];
  for (const x of v) { const l = out.at(-1); if (l && l[1] === x - 1) l[1] = x; else out.push([x, x]); }
  return out.map(([a, b]) => a === b ? a : b === a + 1 ? `${a}, ${b}` : `${a}–${b}`).join(', ');
}
/** The damage over the whole fight, small: where it is dense. */
function skyline(hits, end) {
  const N = 280, bins = Array(N).fill(0);
  for (const [f, , , v] of hits) if (f < end) bins[Math.floor(f / end * N)] += v;
  const top = Math.max(1, ...bins), svg = document.createElementNS(SVG, 'svg'), path = document.createElementNS(SVG, 'path');
  for (const [a, v] of Object.entries({viewBox: `0 0 ${N} 100`, preserveAspectRatio: 'none', 'aria-hidden': 'true'})) svg.setAttribute(a, v);
  path.setAttribute('d', bins.map((v, i) => v ? `M${i} 100V${100 - v / top * 100}h.55V100Z` : '').join(''));
  svg.append(path);
  return svg;
}
