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
  // the letters are the keys, the same in every language
  const p = e.params || {}, [t, name] = KEYS[e.action] || [e.action, e.action], n = T(name);
  if (e.action === 'charge' && +p.hold === SLITHER) return ['C↓', T('Charged attack that waits for dew')];
  return e.action !== 'skill' ? [t, n] : p.unseal ? [t + p.unseal, T('Skill, seal {0}', p.unseal)] : p.hold ? ['E↓', T('Hold skill')] : [t, n];
}
/** Time lost before the presses of a fight: [{who, from, to, sum, why: [[reason, frames]], next: the press, on: who comes on the field}], in frames. The input
 * delay that comes after it is not a part of it: no better rotation would win it back. */
function waitsOf(d) {
  let on = '';
  return d.line.filter(e => e.swap || e.action && !e.auto).flatMap(e => {
    const who = e.char || on, {delay = 0, ...rest} = e.lost || {}, why = Object.entries(rest).sort((a, b) => b[1] - a[1]), sum = why.reduce((n, x) => n + x[1], 0), to = e.at ?? e.f;
    on = e.swap || e.char;
    return sum ? [{who: who || e.swap, from: to - delay - sum, to: to - delay, sum, why, next: e.id, on: e.swap || null}] : [];
  });
}
/** When the fight was free for this press: the press without the wait and the input delay before it. */
const freeAt = e => (e.at ?? e.f) - Object.values(e.lost || {}).reduce((n, x) => n + x, 0);
const GAP = 6; // frames: what is shorter is not drawn, only counted
/** Actions by round: [{len, acts: [{who, t, name, a, b, n}], gaps}]; consecutive attacks form one block. A block ends at `b`, when its action lets the next one be
 * pressed; `till` is always the next press. `swaps` are the switches: {who, from, to, own}, `own` is what the character does on entering. */
function roundSpans(d) {
  const ends = d.closed.length >= 6 ? d.closed.slice(0, 6) : [...d.closed, d.end], ev = d.line.filter(e => e.swap || e.action && !e.auto), gaps = waitsOf(d);
  return ends.map((to, i) => {
    const from = i ? ends[i - 1] : 0, acts = [];
    ev.forEach((e, j) => {
      if (!e.action || e.action === 'wait' || e.f < from || e.f >= to) return;
      const next = ev[j + 1], a = e.f - from, till = Math.min(next?.at ?? next?.f ?? to, to) - from, b = next ? Math.max(a + 1, Math.min(freeAt(next) - from, till)) : till, [t, name] = keyName(e), last = acts.at(-1);
      if (e.action === 'attack' && last?.t === t && last.who === e.char && last.till === a && !gaps.some(g => g.next === e.id && g.sum >= GAP)) { last.b = b; last.till = till; last.n++; last.ids.push(e.id); last.places.push(e.place); } else acts.push({who: e.char, ids: [e.id], places: [e.place], kind: e.action, t, name, a, b, till, n: 1, light: ['dash', 'jump', 'walk'].includes(e.action)});
    });
    // a switch lasts from its press until the next press is possible; some characters do something by themselves on entering
    const swaps = ev.flatMap((e, j) => {
      if (!e.swap || e.at == null || e.at < from || e.at >= to) return [];
      const next = ev[j + 1], own = d.line.find(x => x.auto && x.char === e.swap && x.f >= e.at && x.f <= (next?.f ?? to));
      return [{who: e.swap, from: e.at, to: Math.min(next ? freeAt(next) : to, to), own: own && keyName(own)}];
    });
    return {len: to - from, acts, swaps, gaps: gaps.filter(g => g.from >= from && g.from < to)};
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

/** Why a press had to wait, by the names of the recorder. */
const LOST = {skill: 'skill cooldown', burst: 'burst cooldown', energy: 'no energy', stamina: 'no stamina', dash: 'dash cooldown', swap: 'switch cooldown', state: 'the character is in a stance', pause: 'a pause in the rotation', unknown: 'reason unknown'};
/** The time lost in these gaps by reason, the biggest first: [[reason, frames]]. */
const lostBy = gaps => { const o = {}; for (const g of gaps) for (const [k, n] of g.why) o[k] = (o[k] || 0) + n; return Object.entries(o).sort((a, b) => b[1] - a[1]); };

const SCALES = [['one', 'Round'], ['two', 'Two rounds'], ['all', 'Whole fight']];
/** What is in view: the round (from 0), how far into it, a share of its length, and the scale. It outlives a new calculation of the same team. */
const sight = {team: '', round: 1, off: 0, scale: 'one'};
const LEAD = 6; // points of the round before that stay in view

/** The variant's rotation: the timeline and damage shares. */
function score(m, mean, href, lag, brief) {
  const box = h('div', {class: 'stack', 'aria-busy': 'true'}, h('div', {class: 'wait tall'}, T('Calculating the fight…')));
  fight(m, lag).then(d => box.replaceWith(timeline(m, d, mean, href, () => call('/api/eval', {items: [m], lag: lag || [0, 10], rolls: 300, detail: false}).then(([x]) => { if (x.error) throw new Error(x.error); return x.each; }), brief))).catch(e => { box.removeAttribute('aria-busy'); box.replaceChildren(empty(T('The fight was not calculated: {0}', e.message))); });
  return box;
}
/** The same for a fight already played. `href(key)` is where a share leads, `before` the lengths of the rounds before the last edit. */
function timeline(m, d, mean, href, each, brief = false, before = null) {
  const keys = m.characters.map(x => x.key), team = [...keys].sort().join(), sec = f => point((f / 60).toFixed(1));
  if (sight.team !== team) Object.assign(sight, {team, round: 1, off: 0});
  const list = roundSpans(d), starts = list.map((_, i) => list.slice(0, i).reduce((a, x) => a + x.len, 0)), end = starts.at(-1) + list.at(-1).len, pc = f => f / end * 100;
  const main = Math.min(1, list.length - 1), gaps = list.map((r, i) => i === main ? [] : roundGap(r, list[main]));
  if (sight.round >= list.length) Object.assign(sight, {round: list.length - 1, off: 0});
  const first = k => list[main].acts.find(x => x.who === k)?.a ?? 1e9, order = [...keys].sort((a, b) => first(a) - first(b));

  const fold = k => { const e = h('button', {type: 'button', class: 'deep', 'aria-expanded': String(folds[k]), onclick: () => { folds[k] = !folds[k]; e.setAttribute('aria-expanded', String(folds[k])); details(); }}); return {k, e, rows: h('div', {class: 'extra'}), after: h('div', {class: 'stack'})}; };
  const enemy = fold('enemy'), bonus = fold('bonus'), both = !brief && d.ribbon ? [enemy, bonus] : [];

  // the strip: every round, the damage over the fight and what part of it is in view
  const frame = h('i', {class: 'in-view'}), rounds = list.map((r, i) => h('button', {type: 'button', style: `left:${pc(starts[i])}%;width:${pc(r.len)}%`, title: gaps[i].length ? T('Differs from round {0}: {1}', main + 1, gaps[i].join('; ')) : null, 'aria-label': T('Round {0}', i + 1) + (gaps[i].length ? '. ' + T('Differs from round {0}: {1}', main + 1, gaps[i].join('; ')) : ''), onclick: () => { Object.assign(sight, {round: i, off: 0}); place(); seen(); }}, i + 1, gaps[i].length > 0 && h('span', {class: 'differs'})));
  const overview = h('div', {class: 'overview', role: 'group', 'aria-label': T('Rounds')}, d.ribbon && skyline(d.ribbon.hits, end), frame, rounds);
  const strip = h('div', {class: 'fight-strip'}, h('span', {class: 'name'}, h('b', {}, T('Whole fight'))), overview);

  const blocks = new Map(); // by the press they begin with
  const pressed = []; // [block, its places in the text, the frame, the round, the length]
  const block = (x, i) => {
    const a = starts[i] + x.a, b = starts[i] + x.b, e = h('span', {class: x.light && 'light', style: `left:${pc(a)}%;width:${pc(b - a)}%`, title: `${x.name}${x.n > 1 ? ' ×' + x.n : ''}, ${sec(a)}–${sec(b)} ${T('s')}`});
    blocks.set(starts[i] + x.a, e);
    pressed.push([e, x.places, a, i, b - a]);
    letters.push({e, len: b - a, text: x.t + (x.n > 1 ? x.n : '')});
    return e;
  };
  const idle = list.flatMap((r, i) => r.gaps.map(g => ({...g, round: i, to: Math.min(g.to, end)}))), gapMarks = new Map();
  const gapMark = g => { const e = h('i', {class: g.why[0][0] === 'state' ? 'gap stance' : 'gap', style: `left:${pc(g.from)}%;width:${pc(g.to - g.from)}%`, title: `${T(g.why[0][0] === 'state' ? 'In a stance' : 'Waiting')}, ${sec(g.sum)} ${T('s')}: ${g.why.map(x => T(LOST[x[0]])).join(', ')}`}); gapMarks.set(e, idle.indexOf(g)); return e; };
  const letters = [], ticks = Array.from({length: Math.ceil(end / 300)}, (_, i) => h('em', {style: `left:${pc(i * 300)}%`}, `${i * 5} ${T('s')}`));
  const shares = Object.fromEntries(keys.map(k => [k, h('span', {class: 'dim small num', title: T('Share of the damage of what is shown')})]));
  /** A burst of this character stands in the rotation, even if it was never ready. */
  const wants = k => m.rounds.some(c => c.split(/[;{}]/).some(t => { const w = t.trim().split(/\s+/)[0]; return (meta.alias[w] || w) === k && /\bburst/.test(t); }));
  // three floors: what is pressed, the hits, wherever the character is, and the energy
  const lane = k => h('div', {class: 'lane full', 'data-who': k, style: tint(k, keys)}, h(href ? 'a' : 'span', {class: 'name', href: href?.(k), 'aria-label': href && character(k).name}, face(k, 'round'), h('span', {}, h('b', {}, character(k).name), shares[k])),
    h('div', {class: 'track', onclick: e => press(k, e)}, list.flatMap(r => r.swaps).filter(x => x.who === k).map(x => h('i', {class: 'entry', style: `left:${pc(x.from)}%;width:${pc(x.to - x.from)}%`, title: `${T('Switch to {0}', character(k).name)}${x.own ? ', ' + T('{0} by itself on entering', x.own[1]) : ''}, ${sec(x.to - x.from)} ${T('s')}`}, x.own && x.to - x.from > 40 ? x.own[0] : '')), idle.filter(g => g.who === k && g.sum >= GAP).map(gapMark), d.ribbon && hitLine(k, d.ribbon, end, top), energyLine(k, d.energy?.[k], end, wants(k)), list.map((r, i) => r.acts.filter(x => x.who === k).map(x => block(x, i)))));
  const top = d.ribbon && Math.max(1, ...d.ribbon.chars.flatMap(k => hitsOf(k, d.ribbon, end).map(x => x.sum)));
  const mark = h('b', {hidden: true}), dealt = h('div', {class: 'stretch-told num', role: 'status', hidden: true}), ruler = d.ribbon && stretch(m, d.ribbon, end, mark, dealt, {began: () => { scroll.classList.add('by-hand'); scroll.focus({preventScroll: true}); }, edge: e => { const r = scroll.getBoundingClientRect(); scroll.scrollLeft += e.clientX > r.right - 16 ? 14 : e.clientX < r.right - wide + 16 ? -14 : 0; }});
  const told = h('span', {class: 'dim num told', role: 'status'}), waits = h('p', {class: 'dim small num waits'});
  const inner = h('div', {class: 'fight-line', style: `--s:${pc(300)}%`}, h('div', {class: 'lane axis'}, h('span', {class: 'name'}), h('div', {class: 'track'}, ticks, ruler?.box)), order.map(lane), both.map(x => [h('div', {class: 'fold'}, x.e), x.rows]), h('div', {class: 'borders', 'aria-hidden': 'true'}, starts.slice(1).map(f => h('i', {style: `left:${pc(f)}%`})), mark));
  const scroll = h('div', {class: 'fight-scroll', tabindex: '0', role: 'group', 'aria-label': T('Fight timeline'), onscroll: () => { cut(); moved(); }, onblur: () => scroll.classList.remove('by-hand'), onkeydown: e => { scroll.classList.remove('by-hand'); if (e.shiftKey && /^Arrow(Left|Right)$/.test(e.key)) { e.preventDefault(); keep(ruler?.step(e.key === 'ArrowRight' ? 30 : -30, sight.scale !== 'all' && !sight.off ? starts[sight.round] : scroll.scrollLeft / speed, (scroll.scrollLeft + wide) / speed)); return; } if (facts && e.target === scroll && /^Arrow/.test(e.key) && !e.altKey && !e.ctrlKey && !e.metaKey) { e.preventDefault(); step(/Right|Down/.test(e.key) ? 1 : -1, /Up|Down/.test(e.key)); return; } if (e.key === 'Enter' && e.target === scroll && panel?.now()) { e.preventDefault(); whyOpen = true; panel.draw(panel.now()); panel.box.focus({preventScroll: true}); return; } if (e.key === 'Escape' && !mark.hidden && !panel?.now()) { e.stopPropagation(); ruler.clear(); return; } const to = {Home: 0, End: scroll.scrollWidth}[e.key]; if (to !== undefined && !e.ctrlKey && !e.metaKey) { e.preventDefault(); scroll.scrollLeft = to; } }}, inner);

  // what is chosen and why it is so
  const facts = d.ribbon?.why && {...reasons(d, list, starts, end), idle, rounds: list};
  /** Choose a press, a hit or a bonus, or nothing; its hits are lit and the others dimmed. */
  const choose = (pick, quiet = false) => {
    const had = panel.now(), inside = panel.box.contains(document.activeElement);
    if (pick && had?.kind === pick.kind && had.n === pick.n && had.at === pick.at && !inside) pick = null; // pressed again
    fromText([]);
    panel.draw(pick);
    const about = pick ? aboutHits(facts, pick) : [], now = pick?.kind === 'find' && about.find(x => x.n === pick.at), x = pick && pick.kind !== 'bonus' && (pick.kind === 'find' ? now : pick.kind === 'act' ? facts.acts[pick.n] : pick.kind === 'gap' ? idle[pick.n] : about[0]), act = x && pick.kind !== 'gap' && pick.kind !== 'find' && (pick.kind === 'act' ? x : facts.acts[x.act]);
    inner.classList.toggle('chosen', !!pick);
    for (const e of inner.querySelectorAll('.lane.full')) {
      for (const old of e.querySelectorAll('.lit')) old.remove();
      const own = about.filter(y => y.who === e.dataset.who), line = e.querySelector('.hit-line');
      if (own.length && line) line.append(hitPath(own, end, top, 'lit'));
      if (now && now.who === e.dataset.who && line) line.append(hitPath([now], end, top, 'lit now'));
    }
    overview.querySelector('.found')?.remove();
    if (pick?.kind === 'find') overview.querySelector('svg').after(skyline(about.map(x => [x.f, , , x.dmg]), end, 'found'));
    for (const b of finder?.list.querySelectorAll('button') || []) b.setAttribute('aria-pressed', String(pick?.kind === 'find' && b.dataset.find === pick.n));
    for (const [f, e] of blocks) { e.classList.toggle('on', act?.from === f && pick.kind === 'act'); e.classList.toggle('cause', act?.from === f && pick.kind === 'hit'); }
    for (const [e, n] of gapMarks) e.classList.toggle('on', pick?.kind === 'gap' && pick.n === n);
    marked();
    keepPick(pick);
    lightPlaces(act?.places || []);
    if (quiet) return;
    if (!pick) { if (inside) scroll.focus({preventScroll: true}); return; }
    if (x) { const f = x.from ?? x.f, left = scroll.scrollLeft / speed; if (f < left || f > left + wide / speed) { Object.assign(sight, {round: x.round, off: 0}); place(); } if (x.to && (x.to - x.from) * speed < wide) keep(x.to); keep(x.from ?? x.f); }
    if (now && (now.f * speed < scroll.scrollLeft + 60 || now.f * speed > scroll.scrollLeft + wide - 60)) scroll.scrollLeft = now.f * speed - wide / 2;
    reveal();
  };
  /** The panel stands at the bottom of the window: bring all the lanes above it, or if they do not fit, the one the choice is about. */
  const reveal = () => requestAnimationFrame(() => {
    const pick = panel.now(), full = inner.querySelectorAll('.lane.full'), who = !pick ? null : (pick.kind === 'act' ? facts.acts[pick.n] : pick.kind === 'gap' ? idle[pick.n] : facts.hits.find(x => x.n === (pick.kind === 'find' ? pick.at : pick.n)))?.who ?? (pick.kind === 'find' ? order[0] : null);
    const own = pick && (pick.kind === 'bonus' ? inner.querySelector(`[data-bonus="${pick.n}"]`)?.closest('.lane') : inner.querySelector(`.lane.full[data-who="${who}"]`));
    if (!own) return;
    const free = panel.box.getBoundingClientRect().top - 8, top = Math.max(0, ...[...document.querySelectorAll('.top, .desk-top')].filter(e => getComputedStyle(e).position === 'sticky').map(e => e.getBoundingClientRect().bottom));
    const last = full[full.length - 1].getBoundingClientRect().bottom, fits = pick.kind !== 'bonus' && last - full[0].getBoundingClientRect().top < free - top, under = (fits ? last : own.getBoundingClientRect().bottom) - free;
    if (under > 0) scrollBy({top: under});
  });
  const marked = () => { const pick = panel?.now(); for (const b of box.querySelectorAll('[data-bonus]')) b.setAttribute('aria-pressed', String(pick?.kind === 'bonus' && pick.n === +b.dataset.bonus)); };
  const step = (by, other = false) => {
    const now = panel.now();
    // from a gap to the press before or after it
    if (now?.kind === 'gap') { const g = idle[now.n], n = by > 0 ? facts.acts.findIndex(x => x.from >= g.from) : facts.acts.findLastIndex(x => x.from < g.from); if (n >= 0) choose({kind: 'act', n}); return; }
    if (now?.kind === 'find') {
      const own = aboutHits(facts, now), from = scroll.scrollLeft / speed, i = own.findIndex(x => x.n === now.at), next = i >= 0 ? own[i + by] : by > 0 ? own.find(x => x.f >= from) || own[0] : own.findLast(x => x.f < from) || own.at(-1);
      if (next) choose({...now, at: next.n});
      return;
    }
    if (now && now.kind !== 'bonus') {
      const to = nextPick(facts, now, order, by, other), f = now.kind === 'act' && !other && [facts.acts[now.n].from, to ? facts.acts[to.n].from : by > 0 ? end : 0].sort((x, y) => x - y), g = f ? idle.findIndex(g => g.sum >= GAP && g.from > f[0] && g.from < f[1]) : -1;
      if (g >= 0) choose({kind: 'gap', n: g}); else if (to) choose(to);
      return;
    }
    const n = facts.acts.findIndex(x => x.round === sight.round);
    if (n >= 0) choose({kind: 'act', n});
  };
  /** The choice as it can be found in another fight of the same team: the n-th such press or hit of the round. */
  const alike = (kind, x) => (kind === 'act' ? facts.acts : facts.hits).filter(y => y.round === x.round && y.who === x.who && y.name === x.name);
  const keepPick = pick => {
    if (!pick && lastPick?.kind === 'key') return;
    const x = pick && (pick.kind === 'find' ? {name: pick.n} : pick.kind === 'bonus' ? {name: d.ribbon.buffs[pick.n].id} : pick.kind === 'act' ? facts.acts[pick.n] : pick.kind === 'gap' ? null : facts.hits.find(x => x.n === pick.n));
    lastPick = x ? {team, kind: pick.kind, who: x.who, name: x.name, round: x.round, nth: pick.kind === 'bonus' || pick.kind === 'find' ? 0 : alike(pick.kind, x).indexOf(x)} : null;
  };
  const chooseKept = () => {
    if (lastPick?.team !== team) return;
    if (lastPick.kind === 'find') { if (aboutHits(facts, {kind: 'find', n: lastPick.name}).length) choose({kind: 'find', n: lastPick.name}, true); return; }
    if (lastPick.kind === 'bonus') { const n = d.ribbon.buffs.findIndex(b => b.id === lastPick.name); if (n >= 0) choose({kind: 'bonus', n}, true); return; }
    const x = alike(lastPick.kind, lastPick)[lastPick.nth];
    if (x) choose({kind: lastPick.kind, n: lastPick.kind === 'act' ? facts.acts.indexOf(x) : x.n}, true); else lastPick = null;
  };
  /** Light up the blocks of these places in the text. */
  const fromText = list => {
    const own = new Set(list);
    for (const [e, places] of pressed) e.classList.toggle('from-text', places.some(n => own.has(n)));
    inner.classList.toggle('from-key', list.length > 0);
  };
  /** The block of the choice, for its key in the text. */
  const pickedAct = () => { const x = panel?.now(); return x && ['act', 'hit'].includes(x.kind) ? facts.acts[x.kind === 'act' ? x.n : facts.hits.find(h => h.n === x.n)?.act] : null; };
  const link = {rounds: m.rounds, count: list.length, places: placesOf(m.rounds), played: new Set(d.line.filter(e => e.action && !e.auto).map(e => e.place)), energy: d.energy,
    when: n => { const at = link.places[n].round, last = pressed.filter(([, v, , i]) => i === at && v.some(p => p < n)).sort((a, b) => b[2] - a[2])[0]; return last ? last[2] + last[4] : starts[at]; },
    relight: () => lightPlaces(pickedAct()?.places || []),
    light: own => {
      if (own.length && panel?.now()) choose(null, true);
      fromText(own);
      const at = pressed.filter(x => x[0].classList.contains('from-text')).sort((a, b) => a[2] - b[2]), from = scroll.scrollLeft / speed;
      if (!at.length || !speed) return;
      if (!at.some(x => x[2] >= from && x[2] < from + wide / speed)) { Object.assign(sight, {round: at[0][3], off: 0}); place(); }
      const x = at.find(x => x[2] >= scroll.scrollLeft / speed) || at[0];
      keep(x[2] + x[4]);
      keep(x[2]);
    },
    close: () => choose(null, true),
    bring: () => { inner.scrollIntoView({block: 'center'}); scroll.focus({preventScroll: true}); }};
  const panel = facts && whyPanel(d, facts, {inText: !brief && (() => { const e = litKey(); e?.scrollIntoView({block: 'center'}); e?.focus({preventScroll: true}); }), choose, step, reveal, round: () => sight.round});
  const finder = facts && findList(facts.hits, key => { choose({kind: 'find', n: key}); return panel.now() && panel.box.querySelector('.to-right'); });
  /** A press on a lane: on a block or beside a hit. */
  const press = (k, e) => {
    if (!facts) return;
    scroll.classList.add('by-hand');
    scroll.focus({preventScroll: true});
    const from = [...blocks].find(x => x[1].contains(e.target))?.[0];
    if (gapMarks.has(e.target)) return choose({kind: 'gap', n: gapMarks.get(e.target)});
    if (from !== undefined) return choose({kind: 'act', n: facts.acts.findIndex(x => x.from === from)});
    const r = e.currentTarget.querySelector('.hit-line').getBoundingClientRect(), f = (e.clientX - r.left) / speed, near = facts.hits.filter(x => x.who === k).reduce((a, x) => !a || Math.abs(x.f - f) < Math.abs(a.f - f) || x.f === a.f && x.dmg > a.dmg ? x : a, null);
    if (e.clientY > r.top - 4 && e.clientY < r.bottom + 4 && near && Math.abs(near.f - f) * speed < 14) choose({kind: 'hit', n: near.n});
  };

  /** Scroll as little as needed to see this moment. */
  const keep = f => { const x = f * speed; if (x > scroll.scrollLeft + wide - 20) scroll.scrollLeft = x - wide + 20; else if (x < scroll.scrollLeft) scroll.scrollLeft = x - 20; };
  let speed = 0, wide = 0, shown = ''; // points in a frame, points for the lanes, the round the texts are about
  const names = () => inner.querySelector('.name').offsetWidth;
  /** Give the fight its width for the scale. */
  const lay = () => {
    wide = scroll.clientWidth - names();
    if (wide <= 0) return;
    const usual = Math.max(...list.slice(main).map(r => r.len)), one = Math.max(.5, (wide - LEAD) / usual);
    speed = {one, two: one / 2, all: wide / end}[sight.scale];
    scroll.classList.toggle('fits', sight.scale === 'all');
    inner.style.setProperty('--view', scroll.clientWidth + 'px');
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
    if (shown === sight.scale + i) return;
    shown = sight.scale + i;
    rounds.forEach((e, n) => e.setAttribute('aria-current', String(n === i)));
    details();
  };
  /** What the screen shows: a round, two or all of them, and how long that is and its DPS in words. */
  const inView = () => {
    const [a, b] = {one: [sight.round, sight.round], two: [sight.round, Math.min(list.length - 1, sight.round + 1)], all: [0, list.length - 1]}[sight.scale], from = starts[a], to = starts[b] + list[b].len;
    return {a, b, from, to, name: sight.scale === 'all' ? T('Whole fight') : a === b ? T('Round {0}', a + 1) : T('Rounds {0}', `${a + 1}–${b + 1}`)};
  };
  const tell = () => {
    const {a, b, from, to, name} = inView(), by = {};
    for (const [f, c, , v] of d.ribbon?.hits || []) if (f >= from && f < to) by[d.ribbon.chars[c]] = (by[d.ribbon.chars[c]] || 0) + v;
    const sum = Object.values(by).reduce((x, y) => x + y, 0);
    if (d.ribbon) for (const k of keys) shares[k].textContent = pct(sum && (by[k] || 0) / sum);
    // a stance is not a loss like the others: the character may fight in it by themselves
    const all = lostBy(list.slice(a, b + 1).flatMap(r => r.gaps)), w = all.filter(x => x[0] !== 'state'), lost = w.reduce((n, x) => n + x[1], 0), stance = all.find(x => x[0] === 'state')?.[1] || 0;
    const was = before?.slice(a, b + 1), change = was?.length === b - a + 1 ? to - from - was.reduce((x, y) => x + y, 0) : 0;
    const text = [name, `${sec(to - from)} ${T('s')}` + (Math.abs(change) >= 3 ? ` (${T(change < 0 ? '{0} s shorter than before the edit' : '{0} s longer than before the edit', sec(Math.abs(change)))})` : ''), d.ribbon && T('{0} DPS in this fight', int(sum / (to - from) * 60)), lost >= 3 && T(w.length > 1 ? 'waiting {0} s, mostly {1}' : 'waiting {0} s, {1}', sec(lost), T(LOST[w[0][0]]))].filter(Boolean).join(' · ');
    if (told.textContent !== text) told.textContent = text;
    const idleText = [`${name}, ${lost < 3 ? T('no waiting') : T('waiting: {0} s', sec(lost)) + ` (${w.filter(x => x[1] >= 3).map(([k, n]) => w.length > 1 ? `${T(LOST[k])} ${sec(n)}` : T(LOST[k])).join(', ')})`}`, stance >= 3 && T('in a stance: {0} s', sec(stance))].filter(Boolean).join('; ');
    if (waits.textContent !== idleText) waits.textContent = idleText;
  };
  const details = () => {
    if (!both.length) return;
    const {a, b, from, to, name} = inView(), len = to - from, dealt = list.map((_, i) => i < a || i > b ? 0 : facts.hits.reduce((n, x) => n + (x.round === i ? x.dmg : 0), 0)), at = scroll.scrollLeft;
    const gave = bonusRows(d, dealt, from, len, end, keys, n => choose({kind: 'bonus', n})), met = enemyRows(d, from, len, end, (f, id) => { const x = facts.hits.find(x => x.f === f && x.reactions.includes(id)); if (x) choose({kind: 'hit', n: x.n}); });
    const fill = ({k, e, rows, after}, x, text) => {
      e.replaceChildren(icon('down', folds[k] ? 'turned' : ''), text);
      rows.replaceChildren(...folds[k] ? x.rows.flat(9).filter(Boolean) : []);
      after.replaceChildren(...folds[k] ? x.after.flat(9).filter(Boolean) : []);
      after.hidden = !folds[k];
    };
    fill(enemy, met, T('{0}, on the enemy: {1}', name, [...met.elements, many(met.count, 'reaction', 'reactions')].join(', ')));
    fill(bonus, gave, T('{0}, bonuses: {1}', name, gave.count));
    marked();
    scroll.scrollLeft = at;
  };

  // the lanes and the strip go after the pointer; a finger scrolls the lanes by itself
  byDrag(scroll, e => e.pointerType !== 'touch' && e.target.closest('.track') && !e.target.closest('.ruler'), () => { const from = scroll.scrollLeft; return dx => { scroll.scrollLeft = from - dx; }; });
  byDrag(overview, () => true, e => {
    const r = overview.getBoundingClientRect(), at = e.clientX - r.left, view = frame.getBoundingClientRect(), one = end / r.width;
    // a drag from outside the frame brings its middle to the pointer first
    const from = e.clientX >= view.left && e.clientX <= view.right ? scroll.scrollLeft / speed : at * one - wide / speed / 2;
    return dx => {
      if (sight.scale !== 'all') { scroll.scrollLeft = (from + dx * one) * speed; return; }
      const f = (at + dx) * one, i = Math.max(0, starts.findLastIndex(s => s <= f));
      if (i !== sight.round) { Object.assign(sight, {round: i, off: 0}); seen(); }
    };
  });

  const scales = SCALES.map(([k, name]) => h('button', {type: 'button', 'aria-pressed': String(sight.scale === k), onclick: e => { sight.scale = k; sight.off = 0; for (const b of scales) b.setAttribute('aria-pressed', String(b === e.currentTarget)); lay(); }}, T(name)));
  // what the last edit did to the length of the rounds
  const longer = new Map();
  if (before) list.forEach((r, i) => { const x = before[i] === undefined ? 0 : r.len - before[i]; if (Math.abs(x) >= 3) longer.set(x, [...longer.get(x) || [], i + 1]); });
  const changes = [...longer].map(([x, v]) => (v.length > 1 ? T('Rounds {0}', spanList(v)) : T('Round {0}', v[0])) + ': ' + T(x < 0 ? '{0} s shorter than before the edit' : '{0} s longer than before the edit', sec(Math.abs(x))));
  const same = new Map(); // what differs, and in which rounds
  gaps.forEach((g, i) => { const text = g.join(', '); if (text) same.set(text, [...same.get(text) || [], i + 1]); });
  const box = h('div', {class: 'stack fight', onkeydown: e => { if (e.key === 'Escape' && panel?.now()) { e.stopPropagation(); const x = panel.now(), back = x.kind === 'find' ? finder.open : x.kind === 'bonus' && inner.querySelector(`[data-bonus="${x.n}"]`); choose(null); (back || scroll).focus({preventScroll: true}); } },
    // the panel at the bottom of the window must not hide what has the focus
    onfocusin: e => { if (!panel?.now() || !e.target.closest('.extra')) return; const under = e.target.getBoundingClientRect().bottom - panel.box.getBoundingClientRect().top + 12; if (under > 0) scrollBy({top: under}); }},
    h('div', {class: 'row spread'}, h('div', {class: 'row'}, h('div', {class: 'seg', role: 'group', 'aria-label': T('Scale')}, scales), finder?.open), h('div', {class: 'fight-told'}, told, dealt)),
    finder?.list,
    h('div', {class: 'lanes'}, strip, scroll),
    panel?.box,
    d.ribbon && h('p', {class: 'dim small'}, T('Press a block or a hit to see what it did and why. Drag the lanes or the strip to move, drag along the time to see the DPS of a stretch'), h('span', {class: 'by-keys'}, '. ' + T('From the keyboard: the arrows, and with Shift a stretch'))),
    waits,
    changes.length > 0 && h('p', {class: 'dim small changes'}, changes.join('. ') + '.'),
    list.length < 6 && !d.ended && h('p', {class: 'note'}, T('The fight stopped in round {0}.', list.length)),
    same.size > 0 && h('p', {class: 'gaps-told small'}, h('span', {class: 'differs'}), h('span', {class: 'dim'}, T('Different from round {0}', main + 1)), [...same].map(([text, v]) => h('span', {}, h('b', {}, v.length > 1 ? T('rounds {0}:', spanList(v)) : T('round {0}:', v[0])), ' ' + text))),
    !brief && [both.map(x => x.after), h('p', {class: 'dim small'}, T('E is a skill, E↓ a held skill, Q a burst, N5 five normal attacks, C a charged attack, D a dash, J a jump, W a walk. The space between blocks is an average input delay.') + ' ' + T('The bars under the presses are hits, the taller the more damage; the line below is energy, brighter while it is full.')),
      h('div', {class: 'shares'}, m.characters.map(x => { const v = d.characters[x.key] || 0; return h(href ? 'a' : 'div', {class: 'share', href: href && href(x.key), style: tint(x.key, keys)}, face(x.key, 'round'), h('span', {}, h('b', {}, character(x.key).name), h('span', {class: 'dim small'}, T('C{0}, {1}', x.cons, weapon(x.weapon).name))), h('span', {class: 'num right'}, mean != null && h('b', {}, int(mean * v)), h('span', {class: 'dim small'}, pct(v))), h('u', {}, h('i', {style: `width:${v * 100}%`}))); })),
      fightSections(m, d, each)]);
  new ResizeObserver(lay).observe(scroll);
  if (!brief) { fightLink = Object.assign(link, {box}); queueMicrotask(relink); }
  if (facts) chooseKept();
  return box;
}
/** Follow the pointer once it has moved with the button held. `can(e)` says whether a drag may begin here, `begin(e)` gives what moves it, by the points from the start. The press
 * that ends a drag chooses nothing. */
function byDrag(box, can, begin) {
  let from = null, move = null;
  box.addEventListener('pointerdown', e => { from = e.button === 0 && can(e) ? e : null; move = null; });
  box.addEventListener('pointermove', e => {
    if (!from || e.pointerId !== from.pointerId) return;
    if (!(e.buttons & 1)) { from = null; return; }
    if (!move) { if (Math.abs(e.clientX - from.clientX) < 5) return; move = begin(from); box.setPointerCapture(e.pointerId); box.classList.add('dragged'); }
    move(e.clientX - from.clientX);
  });
  for (const n of ['pointerup', 'pointercancel']) box.addEventListener(n, () => {
    if (move) { const stop = e => { e.stopPropagation(); e.preventDefault(); }; box.addEventListener('click', stop, {capture: true, once: true}); setTimeout(() => box.removeEventListener('click', stop, {capture: true})); box.classList.remove('dragged'); }
    from = move = null;
  });
}
let findOpen = false; // the list of damage outlives a new calculation
/** What damage can be looked for in the fight: a button and the list it opens. */
function findList(hits, choose) {
  const all = findable(hits), sum = hits.reduce((a, x) => a + x.dmg, 0), list = h('div', {class: 'find-list', hidden: !findOpen, onkeydown: e => { if (e.key === 'Escape') { e.stopPropagation(); show(false); open.focus(); } }});
  const fill = () => {
    if (list.childNodes.length) return;
    list.append(...[['kind', 'Kind'], ['element', 'Element'], ['stronger', 'Made stronger by'], ['ability', 'Ability']].filter(([k]) => all[k].length).map(([k, name]) => h('div', {class: 'find-row', role: 'group', 'aria-label': T(name)}, h('span', {class: 'dim small'}, T(name)),
      h('div', {class: 'toggles'}, all[k].map(x => h('button', {type: 'button', 'data-find': x.key, 'aria-pressed': 'false', title: `${findName(x.key)}: ${many(x.count, 'hit', 'hits')}, ${int(x.sum)}`, onclick: () => { show(false); (choose(x.key) || open).focus({preventScroll: true}); }}, k === 'ability' ? [face(x.who, 'round'), h('span', {class: 'unseen'}, character(x.who).name), hitName(x.name)] : [k === 'element' && ELEMENT[x.key.split(':')[1]] && icon(x.key.split(':')[1]), findName(x.key)], h('span', {class: 'dim num small'}, pct(sum && x.sum / sum))))))));
  };
  const open = h('button', {type: 'button', class: 'find-open', 'aria-expanded': String(findOpen), onclick: () => show(!findOpen)}, icon('search'), T('Find damage'));
  // the list closes with a choice, so that the lanes and the panel fit on the screen
  const show = on => { findOpen = on; if (on) fill(); list.hidden = !on; open.setAttribute('aria-expanded', String(on)); };
  if (findOpen) fill();
  return {open, list};
}
/** Drag along the time to see what is dealt in that stretch and by whom. `mark` is drawn over the lanes, the numbers go to `told`, which is hidden without a stretch.
 * `began` is called when a drag begins, `edge` while it goes on, to scroll at the edges. */
function stretch(m, R, end, mark, told, {began, edge}) {
  const box = h('div', {class: 'ruler', title: T('Drag along the time to see the DPS of a stretch')});
  let a = null, at = null; // where a drag began; both ends of the stretch
  const where = e => { const r = box.getBoundingClientRect(); return Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * end; };
  const clear = () => { mark.hidden = told.hidden = true; at = null; };
  const show = b => {
    const [f, t] = [Math.min(a, b), Math.max(a, b)], by = {}, s = (t - f) / 60;
    if (s < .1) return clear();
    at = [a, b];
    for (const [n, c, , v] of R.hits) if (n >= f && n < t) by[R.chars[c]] = (by[R.chars[c]] || 0) + v;
    const sum = Object.values(by).reduce((p, q) => p + q, 0), sec = x => point((x / 60).toFixed(1));
    mark.hidden = told.hidden = false;
    mark.style.cssText = `left:${f / end * 100}%;width:${(t - f) / end * 100}%`;
    told.replaceChildren(h('b', {}, T('{0} DPS in this fight', int(sum / s))), h('span', {class: 'dim'}, `${sec(f)}–${sec(t)} ${T('s')} · ${int(sum)}`), ...m.characters.filter(z => by[z.key]).map(z => h('span', {class: 'row tight'}, face(z.key, 'round'), h('span', {class: 'unseen'}, character(z.key).name), pct(by[z.key] / sum))), tool('close', T('Clear the stretch'), () => { clear(); began(); }));
  };
  box.addEventListener('pointerdown', e => { clear(); a = where(e); box.setPointerCapture(e.pointerId); e.preventDefault(); began(); });
  box.addEventListener('pointermove', e => { if (a !== null && box.hasPointerCapture(e.pointerId)) { edge(e); show(where(e)); } });
  for (const n of ['pointerup', 'pointercancel']) box.addEventListener(n, () => { a = null; });
  /** Move the end of the stretch by `by` frames, or begin one at `from` if there is none in view, `from` to `to`; tells where the end is. */
  const step = (by, from, to) => {
    if (!at || at[1] < from - 60 || at[1] > to + 60) at = [from, from];
    at[1] = Math.max(0, Math.min(end, at[1] + by));
    const [x, y] = at;
    a = x;
    show(y);
    a = null;
    at = [x, y];
    return y;
  };
  return {box, step, clear};
}
const vector = (name, box, path, more = {}) => {
  const svg = document.createElementNS(SVG, 'svg'), line = document.createElementNS(SVG, 'path');
  for (const [a, v] of Object.entries({class: name, viewBox: box, preserveAspectRatio: 'none', ...more})) svg.setAttribute(a, v);
  line.setAttribute('d', path);
  svg.append(line);
  return svg;
};
/** The hits of a character by frame: [{f, sum, all: [[name, damage]]}]. */
function hitsOf(k, R, end) {
  const out = [];
  for (const [f, c, a, v] of R.hits) if (R.chars[c] === k && f < end) { const l = out.at(-1); if (l?.f === f) { l.sum += v; l.all.push([R.abils[a], v]); } else out.push({f, sum: v, all: [[R.abils[a], v]]}); }
  return out;
}
/** These hits as bars; `top` is the damage of the tallest. */
const hitPath = (hits, end, top, name = '') => vector(name, `0 0 ${end} 100`, hits.map(x => `M${x.f} 100V${100 - Math.max(9, Math.sqrt((x.sum ?? x.dmg) / top) * 100)}`).join(''), {'aria-hidden': 'true'});
/** Hits of one character over the fight, the taller the more damage; `top` is the biggest in the team. The height is a root, or one great hit would flatten all the others. The hit under the pointer is named. */
function hitLine(k, R, end, top) {
  const hits = hitsOf(k, R, end), box = h('div', {class: 'hit-line', role: 'img', 'aria-label': T('Hits of {0}: {1}', character(k).name, hits.reduce((s, x) => s + x.all.length, 0))}, hitPath(hits, end, top));
  box.addEventListener('pointermove', e => {
    const r = box.getBoundingClientRect(), one = r.width / end, f = (e.clientX - r.left) / one, x = hits.reduce((a, b) => !a || Math.abs(b.f - f) < Math.abs(a.f - f) ? b : a, null);
    box.title = x && Math.abs(x.f - f) * one < 5 ? [`${point((x.f / 60).toFixed(1))} ${T('s')}`, ...x.all.map(([n, v]) => `${hitName(n)}: ${int(v)}`)].join('\n') : '';
  });
  return box;
}
/** The energy of a character over the fight, up to the cost of the burst; brighter while it is full. Only for those who burst or `want` to: one whose burst never came is the latest of all. */
function energyLine(k, x, end, want) {
  if (!x?.max || !x.bursts.length && !want) return null;
  const y = e => 100 - e / x.max * 100, inside = x.steps.filter(s => s[0] > 0 && s[0] < end), start = x.steps[0][1], last = inside.at(-1)?.[1] ?? start;
  const steps = [[0, start], ...inside], full = steps.map(([f, e], i) => e >= x.max - .05 ? `M${f} 0H${steps[i + 1]?.[0] ?? end}V100H${f}Z` : '').join('');
  const tell = [T('Energy of {0}: {1} at the start of the fight, {2} at the end, {3} to burst', character(k).name, Math.round(start), Math.round(last), int(x.max)), ...x.bursts.filter(([f]) => f < end).map(([f, e]) => `Q, ${point((f / 60).toFixed(1))} ${T('s')}: ${Math.round(e)}/${int(x.max)}`)].join('\n');
  return h('div', {class: 'energy-line', role: 'img', 'aria-label': tell, title: tell}, vector('', `0 0 ${end} 100`, `M0 100V${y(start)}` + inside.map(([f, e]) => `H${f}V${y(e)}`).join('') + `H${end}V100Z`, {'aria-hidden': 'true'}), vector('full', `0 0 ${end} 100`, full, {'aria-hidden': 'true'}));
}
/** Numbers as people write them: 3–6 and 2, 4. */
function spanList(v) {
  const out = [];
  for (const x of v) { const l = out.at(-1); if (l && l[1] === x - 1) l[1] = x; else out.push([x, x]); }
  return out.map(([a, b]) => a === b ? a : b === a + 1 ? `${a}, ${b}` : `${a}–${b}`).join(', ');
}
/** The damage over the whole fight, small: where it is dense. */
function skyline(hits, end, name = '') {
  const N = 280, bins = Array(N).fill(0);
  for (const [f, , , v] of hits) if (f < end) bins[Math.floor(f / end * N)] += v;
  const top = Math.max(1, ...bins);
  return vector(name, `0 0 ${N} 100`, bins.map((v, i) => v ? `M${i} 100V${100 - v / top * 100}h.55V100Z` : '').join(''), {'aria-hidden': 'true'});
}
