'use strict';
// "What is this and why": the panel under the fight timeline that explains the chosen press, hit or bonus. The timeline (timeline.js) says what is
// chosen and lights up the hits it is about. Loaded before timeline.js and uses the pieces of base.js when called.

const REACTIONS = {overload: 'Overloaded', superconduct: 'Superconduct', melt: 'Melt', vaporize: 'Vaporize', frozen: 'Frozen', electrocharged: 'Electro-Charged', 'swirl-hydro': 'Swirl', 'swirl-cryo': 'Swirl', 'swirl-electro': 'Swirl', 'swirl-pyro': 'Swirl', 'crystallize-hydro': 'Crystallize', 'crystallize-cryo': 'Crystallize', 'crystallize-electro': 'Crystallize', 'crystallize-pyro': 'Crystallize', aggravate: 'Aggravate', spread: 'Spread', quicken: 'Quicken', bloom: 'Bloom', hyperbloom: 'Hyperbloom', burgeon: 'Burgeon', burning: 'Burning', lunarcharged: 'Lunar-Charged', lunarbloom: 'Lunar-Bloom', lunarcrystallize: 'Lunar-Crystallize', stellarconduct: 'Stellar-Conduct', stellarswirl: 'Stellar Swirl', shatter: 'Shatter'};

/** The presses and hits of a fight and what leads to what. `acts` are the blocks of the timeline in order of time, `hits` all hits up to `end`. */
function reasons(d, list, starts, end) {
  const R = d.ribbon, acts = list.flatMap((r, i) => r.acts.map(x => ({...x, round: i, from: starts[i] + x.a, to: starts[i] + x.b}))).sort((x, y) => x.from - y.from);
  const press = new Map(acts.flatMap((x, n) => x.ids.map(id => [id, n]))), other = new Map(d.line.filter(e => e.id && !press.has(e.id)).map(e => [e.id, e]));
  const hits = R.hits.map(([f, c, a, dmg], n) => {
    const [cause, element, reactions, stats, gives, taken] = R.why[n];
    return {n, f, who: R.chars[c], name: R.abils[a], dmg, act: press.get(cause) ?? -1, by: other.get(cause), element, reactions, stats: R.stats[stats], gives: gives.map(g => ({bonus: R.gives[g][0], give: R.gives[g][1]})), taken, round: Math.max(0, starts.findLastIndex(s => s <= f))};
  }).filter(x => x.f < end);
  return {acts, hits};
}
/** The hits that the chosen thing is about. */
const aboutHits = ({acts, hits}, pick) => pick.kind === 'gap' ? [] : hits.filter(x => pick.kind === 'act' ? x.act === pick.n : pick.kind === 'hit' ? x.n === pick.n : x.gives.some(g => g.bonus === pick.n));
/** What an arrow leads to from the chosen press or hit: to the next in time or, for `other`, to the nearest one of the character above or below in `order`. */
function nextPick({acts, hits}, pick, order, by, other) {
  const all = pick.kind === 'hit' ? hits : acts, now = all.find((x, n) => (pick.kind === 'hit' ? x.n : n) === pick.n), time = x => x.from ?? x.f, as = x => ({kind: pick.kind, n: pick.kind === 'hit' ? x.n : acts.indexOf(x)});
  if (!now) return null;
  if (!other) {
    // equal hits of one moment look the same, so they count as one
    const same = x => pick.kind === 'hit' && x.f === now.f && x.who === now.who && x.name === now.name && Math.round(x.dmg) === Math.round(now.dmg);
    let i = all.indexOf(now) + by;
    while (all[i] && same(all[i])) i += by;
    return all[i] ? as(all[i]) : null;
  }
  for (let i = order.indexOf(now.who) + by; order[i]; i += by) {
    const own = all.filter(x => x.who === order[i]);
    if (own.length) return as(own.reduce((a, b) => Math.abs(time(b) - time(now)) < Math.abs(time(a) - time(now)) ? b : a));
  }
  return null;
}
/** The bonuses of these hits by the share of their damage: [{bonus, share, range}]. */
function bonusesOf(hits) {
  const all = new Map(), sum = hits.reduce((a, x) => a + x.dmg, 0);
  for (const x of hits) for (const {bonus, give} of x.gives) {
    const b = all.get(bonus) || {bonus, share: 0, range: {}};
    b.share += sum && x.dmg / sum;
    for (const [k, v] of Object.entries(give)) b.range[k] = b.range[k] ? [Math.min(b.range[k][0], v), Math.max(b.range[k][1], v)] : [v, v];
    all.set(bonus, b);
  }
  return [...all.values()].sort((a, b) => b.share - a.share);
}

let whyOpen = false; // on a phone the panel is one line until it is opened
/** The panel. `choose(pick)` chooses another thing, null closes; `step(by)` goes to the neighbour, `reveal` is called when the panel has grown, `round()` is the one in view. */
function whyPanel(d, facts, {choose, step, reveal, round, inText}) {
  const R = d.ribbon, {acts, hits} = facts, sec = f => `${point((f / 60).toFixed(1))} ${T('s')}`, box = h('section', {class: 'why', tabindex: '-1', hidden: true, 'aria-label': T('What is chosen')});
  const total = v => v.reduce((a, x) => a + x.dmg, 0), actName = x => x.name + (x.n > 1 ? ` ×${x.n}` : '');
  const part = (name, ...more) => h('div', {class: 'why-part'}, name && h('h3', {}, name), more);
  const hitRow = x => h('button', {type: 'button', onclick: () => choose({kind: 'hit', n: x.n})}, h('span', {class: 'dim num'}, sec(x.f)), face(x.who, 'round'), h('span', {class: 'grow'}, hitName(x.name)), h('b', {class: 'num'}, int(x.dmg)));
  const bonusRow = (b, share = true) => h('button', {type: 'button', onclick: () => choose({kind: 'bonus', n: b.bonus})}, h('span', {class: 'grow'}, h('b', {}, bonusName(R.buffs[b.bonus])), ' ', h('span', {class: 'dim'}, gives(b.range))), share && h('span', {class: 'num dim'}, pct(b.share)));
  const rows = v => h('div', {class: 'why-rows'}, v);
  const fact = (name, v) => h('div', {}, h('dt', {}, name), h('dd', {class: 'num'}, v));
  /** Who dealt these hits, if not only `who`. */
  const byWhom = (v, who) => {
    const by = {}, sum = total(v);
    for (const x of v) by[x.who] = (by[x.who] || 0) + x.dmg;
    const keys = Object.keys(by).sort((a, b) => by[b] - by[a]);
    return sum > 0 && (keys.length > 1 || keys[0] !== who) && h('div', {class: 'why-whom'}, keys.map(k => h('span', {class: 'row tight num', title: character(k).name}, face(k, 'round'), h('span', {class: 'unseen'}, character(k).name), pct(by[k] / sum))));
  };
  const statRows = s => [
    ...['atk', 'hp', 'def', 'em'].filter(k => s[k] !== undefined).map(k => fact(T(GIVE[k]), int(s[k]))),
    s.cr !== undefined && fact(T('CRIT'), `${pct(Math.min(1, s.cr))} / ${pct(s.cd)}`),
    s.dmgp !== undefined && fact(T('DMG bonus'), pct(s.dmgp)),
    s.rb !== undefined && fact(T('Reaction bonus'), pct(s.rb)),
    s.res !== undefined && fact(T('Enemy RES lets through'), pct(s.res)),
  ];

  const views = {
    gap(g) {
      const next = acts.find(x => x.ids.includes(g.next)), before = acts.findLast(x => x.from < g.from), link = x => rows(h('button', {type: 'button', onclick: () => choose({kind: 'act', n: acts.indexOf(x)})}, h('span', {class: 'dim num'}, sec(x.from)), face(x.who, 'round'), h('span', {class: 'grow'}, `${character(x.who).name} · ${actName(x)}`)));
      return {
        who: g.who, name: `${T(g.why[0][0] === 'state' ? 'In a stance' : 'Waiting')}, ${sec(g.sum)}` + (g.why[0][0] === 'state' ? '' : ': ' + T(LOST[g.why[0][0]])), when: `${point((g.from / 60).toFixed(1))}–${sec(g.to)}`, round: g.round, sum: null,
        parts: [part(null, h('dl', {}, g.why.map(([k, n]) => { const w = T(LOST[k]); return fact(w[0].toUpperCase() + w.slice(1), sec(n)); })), h('p', {class: 'dim small'}, T(g.why[0][0] === 'state' ? 'Only some actions are possible in the stance, so this wait may be a part of the plan.' : 'Without it the press would have come that much earlier. The input delay is not counted.'))),
          part(T('What waited'), next ? link(next) : h('p', {}, g.on ? T('The switch to {0}, {1}', character(g.on).name, sec(g.to)) : '')),
          before && part(T('What came before'), link(before))],
      };
    },
    act(x) {
      const own = aboutHits(facts, {kind: 'act', n: acts.indexOf(x)}), during = hits.filter(y => y.f >= x.from && y.f < x.to);
      return {
        who: x.who, name: `${character(x.who).name} · ${actName(x)}`, when: `${point((x.from / 60).toFixed(1))}–${sec(x.to)}`, round: x.round, sum: total(own) || null,
        parts: [
          part(null, h('dl', {}, fact(T('Set off by this press'), h('b', {}, int(total(own)))), fact(T('Dealt by all while it lasts'), int(total(during)))), byWhom(own, x.who), inText && document.querySelector('.card.round') && h('button', {type: 'button', class: 'to-text', onclick: inText}, T('Show in the rotation'))),
          own.length ? part(T('Hits it set off: {0}', own.length), rows(own.map(hitRow))) : part(null, h('p', {class: 'dim'}, T('This press set off no damage of its own. What it called or strengthened is counted under the presses that used it.'))),
          own.length > 0 && part(T('Bonuses of these hits, by the share of damage'), rows(bonusesOf(own).map(b => bonusRow(b))))],
      };
    },
    hit(x) {
      const act = acts[x.act], near = hits.filter(y => y !== x && y.who === x.who && Math.abs(y.f - x.f) <= 15), what = x.reactions.map(r => T(REACTIONS[r] || r));
      return {
        who: x.who, name: `${character(x.who).name} · ${hitName(x.name)}`, when: sec(x.f), round: x.round, sum: x.dmg,
        parts: [
          part(null, h('dl', {}, fact(T('Damage'), h('b', {}, int(x.dmg))), fact(T('Element'), h('span', {class: 'row tight'}, ELEMENT[x.element] && icon(x.element), T(ELEMENT[x.element] || (x.element === 'physical' ? 'Physical' : 'none')))), what.length > 0 && fact(T('Reaction'), what.join(', ')), statRows(x.stats)),
            x.stats.cr !== undefined && h('p', {class: 'dim small'}, T('Damage is the average with and without a CRIT.')),
            x.f - x.taken > 30 && h('p', {class: 'dim small'}, T('It keeps the stats it had at {0}.', sec(x.taken)))),
          part(T('Set off by'), act ? rows(h('button', {type: 'button', onclick: () => choose({kind: 'act', n: x.act})}, h('span', {class: 'dim num'}, sec(act.from)), face(act.who, 'round'), h('span', {class: 'grow'}, `${character(act.who).name} · ${actName(act)}`))) : h('p', {class: 'dim'}, x.by?.swap ? T('The switch to {0}, {1}', character(x.by.swap).name, sec(x.by.f)) : T('Which press set it off is not known.')),
            near.length > 0 && [h('h3', {}, T('At the same moment')), rows(near.map(hitRow))]),
          x.gives.length ? part(T('Bonuses of this hit: {0}', x.gives.length), rows(bonusesOf([x]).map(b => bonusRow(b, false)))) : part(null, h('p', {class: 'dim'}, T('No bonuses.')))],
      };
    },
    bonus(b, n) {
      const own = aboutHits(facts, {kind: 'bonus', n}), big = [...own].sort((x, y) => y.dmg - x.dmg).slice(0, 20), all = total(hits);
      return {
        name: bonusName(b), when: gaveOf(b), sum: null,
        parts: [
          part(null, h('dl', {}, fact(T('Given by'), b.from ? character(b.from).name : T('The whole team')), fact(T('Acts on'), b.on.length ? b.on.length === Object.keys(d.characters).length ? T('everyone') : b.on.map(k => character(k).name).join(', ') : T('the enemy')), fact(T('Share of the fight\'s damage under it'), h('b', {}, pct(all && total(own) / all))), fact(T('In round {0}', round() + 1), useOf(b.by[round()], b.under[round()])), fact(T('Hits under it'), `${int(own.length)} / ${int(hits.length)}`)), byWhom(own)),
          own.length > 0 && part(own.length > big.length ? T('The biggest hits under it') : T('Hits under it'), rows(big.map(hitRow)))],
      };
    },
  };

  let at = null;
  const draw = pick => {
    const inside = box.contains(document.activeElement);
    at = pick;
    box.hidden = !pick;
    if (!pick) return box.replaceChildren();
    const x = {act: acts, bonus: R.buffs, gap: facts.idle}[pick.kind]?.[pick.n] || hits.find(y => y.n === pick.n), v = views[pick.kind](x, pick.n);
    const body = h('div', {class: 'why-body'}, v.parts.filter(Boolean));
    const more = tool('down', T('Details'), () => { whyOpen = !whyOpen; more.setAttribute('aria-expanded', String(whyOpen)); box.classList.toggle('shut', !whyOpen); reveal(); }, {class: 'why-more', 'aria-expanded': String(whyOpen)});
    box.classList.toggle('shut', !whyOpen);
    box.style.cssText = v.who ? tint(v.who, [v.who]) : '';
    box.replaceChildren(h('div', {class: 'why-head'}, v.who ? face(v.who, 'round') : icon('up'), h('p', {role: 'status'}, h('b', {}, v.name), h('span', {class: 'why-line num'}, h('span', {class: 'dim'}, v.round !== undefined && h('span', {class: 'why-round'}, T('Round {0}', v.round + 1) + ', '), v.when), v.sum !== null && h('b', {class: 'why-sum'}, int(v.sum)))),
      pick.kind !== 'bonus' && [tool('down', T('Previous'), () => step(-1), {class: 'to-left'}), tool('down', T('Next'), () => step(1), {class: 'to-right'})], more, tool('close', T('Close'), () => choose(null))), body);
    if (inside) box.focus({preventScroll: true});
  };
  return {box, draw, now: () => at};
}
