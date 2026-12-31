// A press on a key writes into the text where the caret is (crates/app/ui/typein.js), and blocks are dragged between rounds (drag.js), without a browser: node tools/typein_test.mjs
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const read = p => readFileSync(new URL('../crates/app/ui/' + p, import.meta.url), 'utf8'), line = (text, start) => text.split('\n').find(l => l.startsWith(start)), rotation = read('rotation.js');
const names = {nilou: 'Nilou', nefer: 'Nefer', fischl: 'Fischl'};
const box = vm.createContext({lang: 'en', addEventListener() {}, localStorage: {getItem: () => null}, pick: names, meta: {alias: {}}, character: k => ({en: names[k] || k, name: names[k] || k, weapon: k === 'fischl' ? 'bow' : 'x'}), T: s => s});
const part = name => rotation.slice(rotation.indexOf(`function ${name}(`), rotation.indexOf('\n}\n', rotation.indexOf(`function ${name}(`)) + 2);
vm.runInContext([line(read('edit.js'), 'const real ='), ...['partsOf', 'joinParts', 'oneLine'].map(n => line(rotation, `const ${n} =`)), part('placeOf'), part('pathOf'), ...['stellar', 'ink', 'drag', 'guide', 'typein'].map(f => read(f + '.js')), 'this.x = {typeShort, typeGcsl, typeBlock, untype, putIn, cutFrom, treeOf, codeOf, fromStellar};'].join('\n'), box);
const {typeShort, typeGcsl, typeBlock, untype, putIn, cutFrom, treeOf, codeOf, fromStellar} = box.x, team = ['nilou', 'nefer', 'fischl'];

// ¦ is the caret, before and after; ⟦ ⟧ what is selected
const marks = s => { const a = s.indexOf('¦'); if (a >= 0) return [s.replace('¦', ''), a, a]; return [s.replace(/[⟦⟧]/g, ''), s.indexOf('⟦'), s.indexOf('⟧') - 1]; };
const press = (type, s, what, want) => { const [t, a, b] = marks(s), r = type(t, a, b, what, team); if (!want) return assert.equal(r, null, s); assert(r, s); const v = t.slice(0, r.from) + r.text.trimEnd() + '¦' + r.text.slice(r.text.trimEnd().length) + (r.tail || '') + t.slice(r.to); assert.equal(v, want, s); return v.replace('¦', ''); };
const short = (s, what, want) => { const v = press(typeShort, s, what, want); if (v) assert.equal(fromStellar(v, team).notes.length, 0, v); };
const gcsl = (s, what, want) => { const v = press(typeGcsl, s, what, want); if (v) assert(treeOf(v), v); };
const E = {act: 'skill'}, N = {act: 'attack'}, NILOU = {who: 'nilou'};

short('Nefer E¦ Q', {act: 'charge'}, 'Nefer E CA¦ Q');
short('Nefer E ¦Q', {act: 'dash'}, 'Nefer E D¦ Q');
short('Nefer E Q¦', N, 'Nefer E Q N1¦');
short('Nefer E N1¦ Q', N, 'Nefer E N2¦ Q');
short('Nefer N|3 Q'.replace('|', '¦'), E, 'Nefer N3 E¦ Q');
short('Nefer ⟦E Q⟧ D', {act: 'jump'}, 'Nefer J¦ D');
short('Nefer 2[CA¦ D]', E, 'Nefer 2[CA E¦ D]');
short('Nefer 2[CA D]¦', E, 'Nefer 2[CA D] E¦');
short('Nefer N3(odd)¦ Q', E, 'Nefer N3(odd) E¦ Q');
short('Nilou E -> ¦Nefer E', {act: 'burst'}, 'Nilou E -> Nefer Q¦ E');
short('Nilou E -> ¦', E, null);
short('¦', E, null);
short('Nefer E {if odd: Nefer N3¦}', E, 'Nefer E {if odd: Nefer N3 E¦}');
short('Nefer E {if odd: Nefer N3}¦', E, 'Nefer E {if odd: Nefer N3} Nefer E¦');
short('Nefer E¦', {wait: 30}, 'Nefer E W30f¦');
short('Nefer E 2[CA¦ D] Q', NILOU, 'Nefer E 2[CA D] -> Nilou¦ -> Nefer Q');
short('Nefer 2[CA¦ D](odd)', NILOU, 'Nefer 2[CA D](odd) -> Nilou¦');
short('Nefer Q?¦/N3 E', {act: 'dash'}, 'Nefer Q?/N3 D¦ E');
short('Nefer Q?¦/[N3 CA]', {act: 'dash'}, 'Nefer Q?/[N3 CA] D¦');
short('¦', NILOU, 'Nilou¦');
short('Nefer E¦', NILOU, 'Nefer E -> Nilou¦');
short('Nefer E ->¦', NILOU, 'Nefer E -> Nilou¦');
short('Nefer E¦ Q -> Nilou E', {who: 'fischl'}, 'Nefer E -> Fischl¦ -> Nefer Q -> Nilou E');
short('Nefer E¦ -> Nilou E', {who: 'fischl'}, 'Nefer E -> Fischl¦ -> Nilou E');
short('Nefer E -> ¦Nilou E', {who: 'fischl'}, 'Nefer E -> Fischl¦ -> Nilou E');
short('Nefer E¦\nNilou E', {who: 'fischl'}, 'Nefer E -> Fischl¦\nNilou E');

gcsl('nefer skill¦, burst', {act: 'dash'}, 'nefer skill, dash¦, burst');
gcsl('nefer sk¦ill; nilou burst', {act: 'dash'}, 'nefer skill, dash¦; nilou burst');
gcsl('nefer attack:2¦', N, 'nefer attack:3¦');
gcsl('fischl skill¦', {act: 'charge'}, 'fischl skill, aim¦');
gcsl('nefer¦', E, 'nefer skill¦');
gcsl('¦', E, null);
gcsl('nefer skill¦', NILOU, 'nefer skill; nilou¦');
gcsl('nefer skill¦, burst', NILOU, 'nefer skill; nilou¦; nefer burst');
gcsl('¦nefer skill', NILOU, 'nilou¦; nefer skill');
gcsl('nefer skill¦; nilou burst', {who: 'fischl'}, 'nefer skill; fischl¦; nilou burst');
gcsl('nefer skill¦, burst', {wait: 30}, 'nefer skill; wait(30)¦; nefer burst');
gcsl('if .a.b { nefer skill¦; }', E, 'if .a.b { nefer skill, skill¦; }');

const block = (s, x, isGcsl, want) => { const [t, a, b] = marks(s), r = typeBlock(t, a, b, x, isGcsl, team); assert(r, s); assert.equal(r.text.slice(0, r.from) + '¦' + r.text.slice(r.from), want); if (isGcsl) assert(treeOf(r.text), r.text); };
const when = {when: '.a.b', then: [], els: []}, loop = {loop: '.a.b', body: [{wait: 1}]};
block('Nefer E¦ Q', when, false, 'Nefer E {if .a.b: Nefer ¦} Nefer Q');
block('Nefer E 2[CA¦ D] Q', when, false, 'Nefer E 2[CA D] {if .a.b: Nefer ¦} Nefer Q');
block('Nefer E 2[⟦CA⟧ D]', when, false, 'Nefer E 2[CA D] {if .a.b: Nefer ¦}');
block('Nefer E ⟦2[CA D]⟧ Q', when, false, 'Nefer E {if .a.b: Nefer 2[CA D]¦} Nefer Q');
block('Nefer E ⟦Q⟧', when, false, 'Nefer E {if .a.b: Nefer Q¦}');
block('Nefer E¦', loop, false, 'Nefer E {while .a.b: Nefer W1f}¦');
block('Nefer E¦', {wait: 30}, false, 'Nefer E W30f¦');
block('nefer skill¦; nilou skill', when, true, 'nefer skill; if .a.b { ¦} nilou skill');
block('nefer skill¦', loop, true, 'nefer skill; while .a.b { wait(1); }¦');

const back = (s, isGcsl, want) => { const [t, a] = marks(s), r = untype(t, a, isGcsl, team); assert.equal(r && t.slice(0, r.from) + r.text + '¦' + t.slice(r.to), want, s); };
back('Nefer E N3¦ Q', false, 'Nefer E N2¦ Q');
back('Nefer E CA¦ Q', false, 'Nefer E¦ Q');
back('Nefer E -> Nilou¦', false, 'Nefer E¦');
back('¦Nefer E', false, null);
back('Nefer E ¦N3', false, 'Nefer ¦N3');
back('Nefer ¦E N3', false, null);
back('nefer skill, dash¦, burst', true, 'nefer skill¦, burst');
back('nefer attack:3¦', true, 'nefer attack:2¦');

// blocks: new ones, copies, and those that come from another part of the rotation
const put = (code, x, to, want) => { const v = treeOf(code); putIn(v, x, to); assert.equal(codeOf(v), want); };
const fresh = {act: 'charge', who: 'nefer', fresh: true};
put('nefer skill, burst', fresh, {path: '0', j: 1}, 'nefer skill, charge, burst');
put('nefer skill; nilou skill', fresh, {path: '1', after: true}, 'nefer skill; nilou skill, charge');
put('fischl skill', fresh, {path: '0', j: 1}, 'fischl skill, aim');
put('', fresh, {path: ''}, 'nefer charge');
put('if .a.b { } else { nilou skill; }', fresh, {path: '0.then', after: true}, 'if .a.b { nefer charge; } else { nilou skill; }');
put('nefer skill; nilou skill', {node: {who: 'fischl', acts: []}}, {path: '1', after: false}, 'nefer skill; fischl; nilou skill');
put('nefer skill; nilou skill', {act: 'burst', who: 'nefer'}, {path: '1', after: true}, 'nefer skill; nilou skill; nefer burst');
put('nefer skill', {act: 'burst', who: 'nefer'}, {path: '0', after: true}, 'nefer skill, burst');
assert.equal(putIn(treeOf(''), {act: 'burst', fresh: true}, {path: ''}), null);
const cut = (code, path, j, want) => { const v = treeOf(code); cutFrom(v, path, j); assert.equal(codeOf(v), want); };
cut('nefer skill, burst; nilou skill', '0', 1, 'nefer skill; nilou skill');
cut('nefer skill; nilou skill; nefer burst', '1', 0, 'nefer skill, burst');
cut('nefer skill; nilou skill, burst', '1', null, 'nefer skill');


// every key at every place of a text leaves a text that is read without a remark
for (const t of ['Nilou E N3 -> Nefer E 2[CA D](odd) Q?/N3 D', 'Nefer E {if odd: Nilou E | Nefer [Q E]?/[N3 N3]} Fischl hE Q?1', 'Nilou E Q?(Nefer E>0.5) W1.5\nNefer 3[N1 CA] -> {while .a.b > 3: Nefer W1f} Nilou E']) for (let i = 0; i <= t.length; i++) {
  const read = (v, what) => { const {notes} = fromStellar(v, team); assert.equal(notes.length, 0, `${what} at ${i}: ${v}: ${notes}`); };
  for (const what of [E, N, {act: 'burst?'}, {wait: 30}, NILOU, {who: 'fischl'}]) { const r = typeShort(t, i, i, what, team); if (r) read(t.slice(0, r.from) + r.text + (r.tail || '') + t.slice(r.to), JSON.stringify(what)); }
  // the new condition is still empty, which is told
  const r = typeBlock(t, i, i, when, false, team), u = untype(t, i, false, team);
  read(r.text.replace(/\{if \.a\.b: \w* ?\}/, '{if .a.b: Nefer E}'), 'if');
  if (u) read(t.slice(0, u.from) + u.text + t.slice(u.to), 'back');
}
console.log('typein: ok');
