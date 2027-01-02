'use strict';
// Builds of a character: saved ones, those of the user's other teams, putting a picked one on in the inventory, and what one more
// step of leveling would give the team. After Stellar Optimizer (docs/interface.md). Loaded before base.js and uses its pieces when called.

// ---------------------------------------------------------------------------------------------
// Saved builds: the weapon and the artifacts, without the character's own levels

const GEAR = ['weapon', 'refine', 'arm', 'params', 'sets', 'sands', 'goblet', 'circlet', 'free', 'own'];
const gearOf = x => clone(Object.fromEntries(GEAR.filter(k => x[k] !== undefined).map(k => [k, x[k]])));
const savedBuilds = () => { try { return modern(JSON.parse(localStorage.getItem('builds'))) || []; } catch { return []; } };
const storeBuilds = v => { try { localStorage.setItem('builds', JSON.stringify(v)); } catch { throw new Error(T('This browser has no space left for saved data')); } };
/** The order of fields and stats must not matter. */
const buildKey = x => JSON.stringify(gearOf(x), (_, v) => v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => a < b ? -1 : 1)) : v);
/** Dress the character of the open team; what the build lacks is removed, such as the weapon's level. */
const dress = (k, gear) => edit1(k, x => { for (const f of GEAR) delete x[f]; Object.assign(x, clone(gear)); });
const gearNote = g => [weapon(g.weapon).name, setsName(g)].join(' · ');

function buildMenu(x, button) {
  const k = x.key, now = buildKey(x), e = ed, wear = g => { if (ed === e) dress(k, g); }, saved = savedBuilds().filter(b => b.character === k);
  const others = own.filter(t => t.id !== e.id).flatMap(t => { const y = t.model.characters.find(y => y.key === k); return y && y.weapon ? [{name: t.name, gear: gearOf(y), key: buildKey(y)}] : []; }).filter((b, i, a) => b.key !== now && a.findIndex(c => c.key === b.key) === i).slice(0, 8);
  const row = b => ({face: armFaceSmall(b.gear.weapon), text: b.name, note: setsName(b.gear), now: buildKey(b.gear) === now, on: () => wear(b.gear)});
  openMenu(button, [
    ...mineCharacter(k) ? [{icon: 'user', text: T('What they wear in the game'), on: () => wearReal(k)}] : [],
    {icon: 'base', text: T('Their best build in the Base'), on: guard(async () => { const g = await gearFor(k); wear(gearOf(g)); })},
    ...saved.length ? [null, T('Saved builds'), ...saved.map(row)] : [], ...others.length ? [null, T('From my other teams'), ...others.map(row)] : [],
    null, {icon: 'plus', text: T('Save this build'), on: guard(() => { const n = nameBuild(k, x); storeBuilds([...savedBuilds(), {id: Date.now().toString(36), character: k, name: n, gear: gearOf(x)}]); say(T('The build is saved: {0}', n), T('Rename'), () => buildsDialog(k)); })},
    ...saved.length ? [{icon: 'tune', text: T('All saved builds'), on: () => buildsDialog(k)}] : []], {label: T('Build')});
}
const armFaceSmall = w => h('span', {class: 'tile small-tile'}, picture('weapons', w) || icon('blade'));
/** The first free name out of what the build is made of. */
function nameBuild(k, x) {
  const base = weapon(x.weapon).name, taken = savedBuilds().filter(b => b.character === k).map(b => b.name);
  let n = base;
  for (let i = 2; taken.includes(n); i++) n = `${base} ${i}`;
  return n.slice(0, 120);
}
/** Saved builds of one character: use, rename, delete. */
function buildsDialog(k) {
  const e = ed, box = h('div', {class: 'stack'}), put = f => { try { storeBuilds(f(savedBuilds())); } catch (err) { say(err.message); } };
  const draw = () => {
    const list = savedBuilds().filter(b => b.character === k), x = e.model.characters.find(y => y.key === k), now = x && buildKey(x);
    box.replaceChildren(...list.length ? list.map(b => h('section', {class: 'card build-line'}, h('div', {class: 'row spread'},
      h('label', {class: 'title'}, h('input', {value: b.name, maxlength: 120, 'aria-label': T('Name of the build'), onchange: y => { const n = y.target.value.trim(); if (n) put(v => v.map(c => c.id === b.id ? {...c, name: n} : c)); else y.target.value = b.name; }}), icon('pencil')),
      h('div', {class: 'row tight'}, buildKey(b.gear) === now ? h('b', {class: 'tag now'}, T('Now')) : x && act('check', T('Use'), () => { shut(); if (ed === e) dress(k, b.gear); }),
        tool('bin', T('Delete'), () => { put(v => v.filter(c => c.id !== b.id)); draw(); say(T('Deleted: {0}', b.name), T('Undo'), () => { put(v => [...v, b]); if ($('dialog').about === 'builds') draw(); }); }, {class: 'risky'}))),
      h('div', {class: 'row'}, armTile({weapon: b.gear.weapon, refine: b.gear.refine}), (b.gear.sets || []).map(suitTile), h('span', {class: 'dim'}, gearNote(b.gear)), b.gear.own ? h('span', {class: 'tag'}, T('Real artifacts')) : h('span', {class: 'row tight'}, ['sands', 'goblet', 'circlet'].map(s => h('span', {title: stat(b.gear[s])}, statIcon(b.gear[s]))))))) : [empty(T('No saved builds yet. “Save this build” is in the same menu.'))]);
  };
  draw();
  dialog(h('div', {class: 'dialog-head'}, h('h2', {class: 'row'}, face(k, 'round'), T('Saved builds')), tool('close', T('Close'), shut)), box);
  Object.assign($('dialog'), {about: 'builds'}).classList.add('middle');
}

// ---------------------------------------------------------------------------------------------
// Putting picked artifacts on

/** Characters of the open team whose artifacts are picked but not worn. */
const unworn = () => ed.model.characters.filter(x => { const f = piecesOf(x); return f && !f.worn; }).map(x => x.key);
/** Who loses what: a window with the changes, and a checkbox for every character. */
function putOnDialog(keys) {
  const five = Object.fromEntries(keys.map(k => [k, piecesOf(ed.model.characters.find(x => x.key === k)).list])), on = new Set(keys), box = h('div', {class: 'stack'});
  const tiny = x => h('span', {class: 'row tight piece-tiny'}, suitFace(low(x.setKey)), statIcon(GOOD_STAT[x.mainStatKey]), h('b', {class: 'num'}, '+' + x.level));
  const go = act('check', '', () => { shut(); putMine(m => { for (const k of on) for (const x of five[k]) giveTo(m, 'artifacts', mine.artifacts.indexOf(x), goodName(k)); }, () => { behind = false; route(); }, T('The artifacts are put on here. Nothing changes in the game itself.')); }, 'main');
  const draw = () => { go.disabled = !on.size; go.lastChild.textContent = T('Put on: {0}', many(on.size, 'character', 'characters')); };
  box.append(...keys.map(k => { const worn = wornBy('artifacts', k), moved = five[k].filter(x => !worn.includes(x)), from = [...new Set(moved.filter(x => x.location).map(whose))];
    return h('section', {class: 'card'}, h('div', {class: 'row spread'}, h('label', {class: 'check'}, h('input', {type: 'checkbox', checked: true, onchange: e => { if (e.target.checked) on.add(k); else on.delete(k); draw(); }}), face(k, 'round'), h('b', {}, character(k).name)), from.length > 0 && h('span', {class: 'row tight dim small'}, T('Takes from'), from.map(f => h('span', {class: 'row tight'}, face(f, 'round'), character(f).name)))),
      h('div', {class: 'swaps'}, moved.map(x => { const old = worn.find(y => y.slotKey === x.slotKey); return h('span', {class: 'row tight'}, icon(x.slotKey), old ? tiny(old) : h('span', {class: 'dim'}, '—'), icon('next'), tiny(x)); }))); }));
  draw();
  dialog(dialogHead(T('Put the artifacts on')), empty(T('In the inventory of this site. Whoever loses a piece gets the one it is swapped for.')), box, h('div', {class: 'row foot'}, go, h('button', {type: 'button', onclick: shut}, T('Cancel'))));
  $('dialog').classList.add('middle');
}

// ---------------------------------------------------------------------------------------------
// What raises the team's damage

const STEP_STATS = ['atk%', 'hp%', 'def%', 'em', 'er', 'cr', 'cd'];
/** Standard artifacts as the sums they stand for, so that one roll can be added to them. */
function asSums(x) {
  const v = {}, add = (k, n) => { v[k] = (v[k] || 0) + (GOOD_OF[k].endsWith('_') ? n / 100 : n); };
  for (const k of ['hp', 'atk', x.sands, x.goblet, x.circlet]) add(k, mainValue({mainStatKey: GOOD_OF[k], rarity: 5, level: 20}));
  meta.subs.forEach((k, i) => add(k, (2 + x.free[i]) * HALF * ROLL[GOOD_OF[k]]));
  return v;
}
/** Every step worth trying: {who, icon, name or arm, note, model}. */
function stepsUp(m) {
  const out = [], base = {...m, characters: m.characters.map(x => ({...x, own: x.own || asSums(x)}))};
  const step = (i, ic, words, f, note) => { const characters = base.characters.map(clone); f(characters[i]); out.push({who: m.characters[i].key, icon: ic, ...words, note, model: {...base, characters}}); };
  m.characters.forEach((x, i) => {
    for (const s of STEP_STATS) { const good = GOOD_OF[s], n = HALF * ROLL[good]; step(i, s, {}, y => { y.own[s] = (y.own[s] || 0) + (good.endsWith('_') ? n / 100 : n); }); }
    Object.entries(TALENTS).forEach(([t, kind], n) => { if (x.talents[n] < 10) step(i, 'star', {name: kind}, y => { y.talents[n]++; }, `${x.talents[n]} → ${x.talents[n] + 1}`); });
    if (x.refine < 5) step(i, 'blade', {arm: x.weapon}, y => { y.refine++; }, `R${x.refine} → R${x.refine + 1}`);
    if ((x.arm || [90])[0] < 90) step(i, 'blade', {name: 'Weapon level'}, y => { delete y.arm; }, `${x.arm[0]} → 90`);
    if ((x.level || [90])[0] < 90) step(i, 'user', {name: 'Level'}, y => { delete y.level; }, `${x.level[0]} → 90`);
    else for (const l of [95, 100]) if ((x.level || [90])[0] < l) step(i, 'user', {name: 'Level'}, y => { y.level = [l, l]; }, `${(x.level || [90])[0]} → ${l}`);
    if (x.cons < 6) step(i, 'plus', {name: 'Constellation'}, y => { y.cons++; }, `C${x.cons} → C${x.cons + 1}`);
  });
  return {base, out};
}
/** 300 fights of one model; they are the same for every model. */
const playOne = async (model, lag) => (await engineAsk({eval: {items: [model], lag, rolls: 300, detail: false}}, 120))[0];
/** Play the models a few at a time while `going()`: the fights of each, or nothing for one without a number. `step(n, r, slow)` hears
    of each; `slow` is one that could be played but did not finish in time in most fights. */
async function playMany(models, lag, going, step) {
  const out = [], left = models.map((_, n) => n);
  pool ||= makePool();
  await Promise.all(Array.from({length: Math.min(pool.n, left.length)}, async () => {
    while (left.length && going()) {
      const n = left.shift();
      let r;
      try { r = await playOne(models[n], lag); } catch { /* such as a constellation it lacks */ }
      const ok = r && !r.error;
      out[n] = ok && 2 * r.whole >= r.each.length ? r : null;
      step(n, out[n], ok && !out[n]);
    }
  }));
  return out;
}
QUESTIONS.raise = {title: () => T('What raises the team’s damage'), box: 'ed-raise', tab: () => 'analysis', key: e => flat(played(e.model)) + e.lag, draw: () => drawRaise(), work: async run => {
  const {base, out} = stepsUp(played(run.e.model)), got = [];
  run.all = out.length;
  run.show = () => got.length ? {rows: out.map(({model, ...s}, n) => got[n] && {...s, gain: got[n].gain}).filter(Boolean).sort((a, b) => b.gain[0] - a.gain[0])} : null;
  await playBase(run, base);
  await playFor(run, out.map(s => s.model), got);
}};
/** The words of a step follow the language, so they are not kept with the answer. */
const stepName = s => s.arm ? weapon(s.arm).name : s.name ? T(s.name) : stat(s.icon).replace(/%$/, '');
const stepNote = s => s.note || '+' + figure(GOOD_OF[s.icon], HALF * ROLL[GOOD_OF[s.icon]]);
let allSteps = false, stepKind = 'all';
function drawRaise() {
  const box = $('ed-raise');
  if (!box) return;
  box.hidden = !asksNow() || !ed.model.characters.length;
  if (box.hidden) return;
  const e = ed;
  const seg = answered => answered && h('div', {class: 'seg', role: 'group', 'aria-label': T('Show')}, [['all', T('Everything')], ['rolls', T('Artifact rolls')], ['rest', T('Levels')]].map(([k, n]) => h('button', {type: 'button', 'aria-pressed': String(k === stepKind), onclick: () => { stepKind = k; drawRaise(); }}, n)));
  const {data: r, run, old, full, head, notes} = askHead('raise', T('What raises the team’s damage'), seg(askedNow(e.id, 'raise')?.show() || answersOf(e.id).raise?.data));
  const kinds = {all: () => true, rolls: s => STEP_STATS.includes(s.icon), rest: s => !STEP_STATS.includes(s.icon)}, rows = r ? r.rows.filter(kinds[stepKind]) : [], good = rows.filter(s => s.gain[0] > s.gain[1] && s.gain[0] >= .0005), top = good[0]?.gain[0] || 1, some = allSteps ? rows : good.slice(0, 12);
  const line = s => h('a', {class: 'step', href: deskLink(e.id, s.who), style: tint(s.who), title: `± ${pct(s.gain[1])}`}, face(s.who, 'round'), h('span', {class: 'cut'}, STEP_STATS.includes(s.icon) ? statIcon(s.icon) : icon(s.icon), ' ', stepName(s), ' ', h('span', {class: 'dim num'}, stepNote(s))), h('b', {class: 'num ' + (good.includes(s) ? 'good' : 'dim')}, (s.gain[0] > 0 ? '+' : '') + pct(s.gain[0])), h('i', {class: 'bar', style: `width:${Math.max(0, Math.min(1, s.gain[0] / top)) * 100}%`}));
  box.replaceChildren(...[head,
    !r && !run && empty(T('One more roll of every stat, one more level of every talent, refinement and constellation: each is played in the same 300 fights.')),
    ...notes,
    r && (some.length ? h('div', {class: 'steps-up' + (old ? ' old' : ''), 'data-rows': true}, some.map(line)) : full && empty(T('Nothing here gives a noticeable gain.'))),
    r && rows.length > good.slice(0, 12).length && h('button', {type: 'button', class: 'quiet', onclick: () => { allSteps = !allSteps; drawRaise(); }}, allSteps ? T('Only the best') : T(r.cut ? 'Show the best {0}' : 'Show all: {0}', rows.length))].filter(Boolean));
}
