// The reference of the rotation (crates/app/ui/guide.js, asks.js) without a browser: node tools/asks_test.mjs
// That the engine understands every line is checked by crates/ananke/tests/asks.rs.
import {readFileSync, readdirSync} from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const read = p => readFileSync(new URL('../' + p, import.meta.url), 'utf8');
const kits = 'crates/ananke/src/sim/kits/';
const box = vm.createContext({lang: 'en', addEventListener() {}, localStorage: {getItem: () => null}, navigator: {language: 'en'}, document: {documentElement: {}}, pick: {}, meta: {alias: {}}, character: k => ({en: {nilou: 'Nilou', nefer: 'Nefer'}[k] || k, name: k, weapon: 'x'}), T: (s, ...a) => s.replace(/\{(\d)\}/g, (_, i) => a[i])});
const rotation = read('crates/app/ui/rotation.js'), line = (text, start) => text.split('\n').find(l => l.startsWith(start));
vm.runInContext([line(read('crates/app/ui/edit.js'), 'const real ='), ...['partsOf', 'joinParts', 'oneLine'].map(n => line(rotation, `const ${n} =`)), line(read('crates/app/ui/fight.js'), 'const bonusName ='), "const gives = () => 'gives';", ...['stellar', 'ink', 'asks', 'guide'].map(f => read(`crates/app/ui/${f}.js`)), 'this.x = {ASKS, COMMON, FIGHT, GCSL, askOf, notationOf, asksOf, withCondition, withGcslCondition, hasWord, fromStellar, treeOf, inkOf};'].join('\n'), box);
const {ASKS, COMMON, FIGHT, GCSL, askOf, notationOf, asksOf, withCondition, withGcslCondition, hasWord, fromStellar, treeOf, inkOf} = box.x, team = ['nilou', 'nefer'];

// every line has both languages, and no two say the same about one character
for (const [k, v] of Object.entries(ASKS)) {
  for (const [what, en, ru] of v) assert(en && /[а-яё]|^[Сс]\d$|^а\d$/i.test(ru) && !/[а-яё]/i.test(en), `${k} ${what}`);
  assert.equal(new Set(v.map(x => x[0])).size, v.length, k);
  assert.equal(new Set(v.filter(x => x[0] !== 'oz?').map(x => x[2])).size, v.filter(x => x[0] !== 'oz?').length, `${k}: two lines with the same words`);
}

// a status that a kit sets is in the reference, or here if it says nothing to a player: pauses inside a kit, marks for its own use
const INTERNAL = new Set(`chiori-c4-lockout collei-a4-modcheck chasca-plunge-available ifa-plunge-available wanderer-plunge-available dori-a1 dehya-burst-kick dehya-jump-kick-window
  furina-fanfare-debounce furina-a1 furina-c6-ousia-heal gaming-man-chai gaming-a1 gaming-c4 leap-back mavuika-cdc-lockout moonridge-dew-timer mona-c2-hexerei-post-burst-ca nahida-q-within
  prune-c6-window skirk-burst-extinction-anim skirk-hold-e-anim wanderer-a4-prevent xianyun-a4-window lohen-c2-evilsbane lumidouce-scent-reset flins-c1 fischl-c6-hexerei layla-c4 nicole-c4
  chasca-c6 diligent-refinement venti-c2-breeze xilonen-c2 fast-skill wanderer-a1-electro travelercryo-upgrade-c2
  opal-fire-state masque-of-the-red-death travelerpyro-e mizuki-revelation mualani-surfing sethos-a4 sigewinne-skill`.split(/\s+/));
const told = new Set(Object.values(ASKS).flat().map(x => /^(?:status|field|each)\.(.+)$/.exec(x[0])?.[1]).filter(Boolean)), missing = [];
let source = '';
for (const f of readdirSync(new URL('../' + kits, import.meta.url))) {
  const text = read(kits + f).split('#[cfg(test)]')[0], names = Object.fromEntries([...text.matchAll(/const (\w+): &str = "([^"]+)"/g)].map(m => [m[1], m[2]]));
  source += text;
  for (const [, args] of text.matchAll(/\badd_(?:global_)?status\(([^;]*?)\)(?:;|,?\n)/g)) {
    const keys = [...args.matchAll(/"([\w-]+)"/g)].map(m => m[1]).concat([...args.matchAll(/\b[A-Z][A-Z\d_]+\b/g)].map(m => names[m[0]]).filter(Boolean));
    for (const k of keys) if (!/icd|-cd$/i.test(k) && !told.has(k) && !INTERNAL.has(k)) missing.push(`${f}: ${k}`);
  }
}
assert.deepEqual(missing, [], 'statuses that the reference does not tell about');
for (const k of told) assert(source.includes(`"${k}"`), `${k}: no kit has this status`);

// the user's own question, 2026-12-31: how long the status of Nefer that turns cores into seeds lasts
assert.equal(askOf('nefer', ASKS.nefer[0]), '.nefer.status.nefer-seeds > 60');
assert.equal(askOf('bennett', ASKS.bennett[0]), '.status.bennettburst > 60');
assert.equal(askOf('nefer', ['shadow-dance?']), '.nefer.shadow-dance');
assert.equal(askOf('nefer', ['seeds']), '.nefer.seeds > 0');

// every example of the notation is read without a remark, and every condition fits into it
for (const [title, v] of notationOf('Nilou', 'Nefer', ...team)) for (const [x] of v) for (const part of x.split('\n\n')) {
  const r = fromStellar(part, team);
  assert(r.code && !r.notes.length && treeOf(r.code), `${title}: ${part}: ${r.notes}`);
  assert(!inkOf(part, team).some(p => p.kind === 'bad'), part);
}
for (const [x] of GCSL(...team)) assert(treeOf(x), x);
const all = [...COMMON.map(x => '.nefer.' + x[0]), ...FIGHT.map(x => x[0]), ...Object.entries(ASKS).flatMap(([k, v]) => v.map(x => askOf(k, x)))];
for (const c of all) { const r = fromStellar(`Nilou E -> {if ${c}: Nefer Q | Nefer N2}`, team); assert(!r.notes.length && r.code.includes(`if ${c} {`), `${c}: ${r.code} ${r.notes}`); }

// bonuses of the fight: only those that end, on the giver if they have it, on the enemy by what they lower
const buff = (id, from, on, range, lasts = 600) => ({id, from, on, range, lasts, name: id, en: id});
const asked = asksOf(team, [buff('nilou-a1-em', 'nilou', team, {em: [100, 100]}), buff('forever', 'nilou', ['nilou'], {em: [1, 1]}, null), buff('gift', 'nilou', ['nefer'], {em: [1, 1]}), buff('dm-res', 'nefer', [], {'res-dendro': [-.3, -.3]}), buff('nefer-seeds', 'nefer', ['nefer'], {})]);
const fight = k => asked.find(x => x[0] === k)[1].find(p => p.title === 'Bonuses in this fight')?.lines.map(x => x.code);
assert.deepEqual([...fight('nilou')], ['.nilou.status.nilou-a1-em > 60', '.nefer.status.gift > 60']);
assert.deepEqual([...fight('nefer')], ['.debuff.res.t0.dm-res']);

// a condition put into the text: the marks [ ] show what is selected, | where the caret goes
const put = (s, want) => { const a = s.indexOf('⟦'), b = s.indexOf('⟧') - 1, clean = s.replace(/[⟦⟧]/g, ''), r = withCondition(clean, a, b, '.x > 1', team); assert.equal(r.text.slice(0, r.from) + '¦' + r.text.slice(r.from), want, s); };
put('Nilou E -> Nefer E ⟦N3⟧ Q', 'Nilou E -> Nefer E {if .x > 1: Nefer N3¦} Nefer Q');
put('Nilou E -> Nefer E ⟦⟧', 'Nilou E -> Nefer E {if .x > 1: Nefer ¦}');
put('Nilou E -> ⟦Nefer E⟧ -> Nilou Q', 'Nilou E -> {if .x > 1: Nefer E¦} -> Nilou Q');
put('⟦⟧', '{if .x > 1: ¦}');
put('Nilou E {if ⟦⟧: Nilou Q}', 'Nilou E {if .x > 1¦: Nilou Q}');
put('Nilou E {if .a.burst.ready &&⟦⟧: Nilou Q}', 'Nilou E {if .a.burst.ready && .x > 1¦: Nilou Q}');

assert.equal(withGcslCondition('nilou skill; nefer attack:3; nilou burst', 13, 28, '.x > 1').text, 'nilou skill; if .x > 1 { nefer attack:3; } nilou burst');
assert.equal(withGcslCondition('nilou skill; nefer skill, attack:3;', 26, 34, '.x > 1'), null);
assert.equal(withGcslCondition('if  { nefer skill; }', 3, 3, '.x > 1').text, 'if .x > 1 { nefer skill; }');
assert(hasWord('семян на поле', 'семена') === false && hasWord('превращаются в семена', 'семя') && hasWord('откат навыка', 'навыков'));

// Russian for everything the window says
const i18n = read('crates/app/ui/i18n.js'), guide = read('crates/app/ui/guide.js');
const says = [...guide.matchAll(/\bT\('((?:[^'\\]|\\.)+)'/g)].map(m => m[1]).concat([...guide.matchAll(/title: '([^']+)'/g)].map(m => m[1]), [...guide.matchAll(/[?:] '([A-Z][^']+\.)'/g)].map(m => m[1]), notationOf('A', 'B', 'a', 'b').flatMap(([t, v]) => [t, ...v.map(x => x[1])]), GCSL('a', 'b').map(x => x[1]));
for (const s of says) assert(i18n.includes(`'${s}': '`), `no Russian for: ${s}`);
console.log('asks: ok');
