// Undo of a team with several rotations (crates/app/ui/history.js and edit.js), without a browser:
// node tools/history_test.mjs
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import strict from 'node:assert/strict';

const read = f => readFileSync(new URL('../crates/app/ui/' + f, import.meta.url), 'utf8');
const box = vm.createContext({meta: {alias: {}, subs: [], weapons: [], sets: []}, addEventListener: () => {}, localStorage: {getItem: () => null, setItem: () => {}}, setTimeout: () => 0, clearTimeout: () => {}, structuredClone,
  T: (s, ...a) => s.replace(/\{(\d)\}/g, (_, i) => a[i]), settleSources: () => [], bareModel: m => m, teamKey: k => k, teamId: v => v.join('-'), $: () => null, baseTeams: []});
// what the page draws and stores is left out
const quiet = 'const keepSoon = () => {}, drawEditor = () => {}, drawStatus = () => {}, drawSaves = () => {};';
const edit = read('edit.js').replace(/^const runKey = .*$/m, 'const runKey = () => 0;').replace('function trouble(m) {', 'function trouble(m) { return null;');
const parts = read('rotation.js').split('\n').filter(l => /^const (partsOf|joinParts|splits|partsNow|setApart) =/.test(l));
vm.runInContext([quiet, ...parts, read('stellar.js'), read('history.js'), edit, `this.x = {change, manage, undo, redo, unpack, pack, addRotation, chooseRotation, removeRotation, settleRotations, handOverAll, unsaved, rotationNow, nextName, canTravel, inHand, bring, splits,
  open: m => { ed = {model: settleRotations(unpack(m)), past: [], next: [], steps: 0, jumps: [], cuts: {}, turn: 0, tag: null}; return ed; }};`].join('\n'), box);
// the arrays of the page belong to another realm
const flat = x => x === undefined ? x : JSON.parse(JSON.stringify(x)), assert = {...strict, deepEqual: (a, b) => strict.deepEqual(flat(a), flat(b))};
const {change, manage, undo, redo, pack, addRotation, chooseRotation, removeRotation, handOverAll, unsaved, rotationNow, nextName, canTravel, inHand, bring, splits, open} = box.x;

const team = (text, ...keys) => ({characters: keys.map(key => ({key})), rounds: Array(6).fill(text), dry: false});
const six = s => m => { m.rounds = Array(6).fill(s); }, now = e => e.model.rounds[0], go = i => manage(m => chooseRotation(m, i)), all = e => e.model.rotations.map(r => (r.rounds || e.model.rounds)[0]);
const copy = () => manage(m => addRotation(m, [...m.rounds]));

// a team with one rotation is stored as before, and what was stored before is read
const one = team('danica skill', 'danica', 'odette');
let e = open(one);
assert.deepEqual((pack(e.model)), one);
const old = {...one, rotations: [{name: 'A', rounds: Array(6).fill('odette skill')}, {name: 'B'}]};
assert.deepEqual((pack(open(old).model)), old);

// choosing and adding are no steps, and every rotation has its own
e = open(one);
copy();
go(0);
assert.equal(e.past.length, 0);
change(six('danica burst'));
go(1);
assert.equal(canTravel(e, e.past), false);
change(six('odette burst'));
go(0);
undo();
assert.deepEqual(all(e), ['danica skill', 'odette burst']);
go(1);
assert.equal(canTravel(e, e.next), false);
change(six('odette skill'));
undo(); undo(); undo();
assert.deepEqual(all(e), ['danica skill', 'danica skill']);
redo(); redo();
assert.equal(now(e), 'odette skill');
// a change in one leaves what was taken back in the other
go(0);
redo();
assert.deepEqual(all(e), ['danica burst', 'odette skill']);

// the gear is shared, so its step is taken back from any rotation, in the order of time
change(m => { m.dry = true; });
change(six('danica attack'));
go(1);
undo();
assert.deepEqual([e.model.dry, ...all(e)], [false, 'danica attack', 'odette skill']);
redo();
assert.equal(e.model.dry, true);

// typing is one step, also when the same field of another rotation was typed in between
e = open(one);
copy();
change(six('danica a'), 'field'); change(six('danica ab'), 'field');
go(0);
change(six('danica x'), 'field');
go(1);
change(six('danica abc'), 'field');
undo();
assert.equal(now(e), 'danica ab');
undo();
assert.equal(now(e), 'danica skill');

// a replaced character: a rotation that was edited since keeps the edit, with the turns of whoever is back
const replace = (a, b) => change(m => { m.characters = m.characters.map(x => x.key === a ? {key: b} : x); handOverAll(m, a, b); });
e = open(one);
copy();
replace('odette', 'mitya');
change(six('mitya burst'));
change(six('mitya burst, attack:2'));
go(0);
undo();
assert.deepEqual([(e.model.characters), all(e)], [[{key: 'danica'}, {key: 'odette'}], ['danica skill', 'odette burst?, attack:2']]);
go(1);
undo();
assert.equal(now(e), 'odette burst?');
redo(); redo();
assert.equal(e.model.characters[1].key, 'mitya');
assert.match(now(e), /^mitya burst/);

// saved versions: an edit is a draft that outlives storing, and undoing past a save makes one again
e = open(one);
change(six('danica burst'));
assert.equal(unsaved(e.model), true);
assert.deepEqual((pack(e.model).rotations), [{name: '', saved: one.rounds}]);
assert.equal(unsaved(open(flat(pack(e.model))).model), true);
e = open(one);
change(six('danica burst'));
manage(m => { rotationNow(m).saved = [...m.rounds]; });
assert.deepEqual([unsaved(e.model), pack(e.model).rotations], [false, undefined]);
undo();
assert.deepEqual([now(e), unsaved(e.model)], ['danica skill', true]);

// the changes go to a copy: this one is as it was saved, Undo brings them back here, and the name given meanwhile stays
manage(m => { const r = rotationNow(m), rounds = m.rounds; m.rounds = [...r.saved]; addRotation(m, [...rounds]); });
go(0);
undo();
assert.deepEqual([all(e), e.model.rotations.map(r => r.name)], [['danica skill', 'danica skill'], ['Rotation 1', 'Rotation 2']]);

// a rotation that comes to an empty place is saved as it comes, and Undo takes both back
e = open(team('', 'danica'));
change(m => bring(m, six('danica skill')));
assert.equal(unsaved(e.model), false);
undo();
assert.deepEqual([now(e), unsaved(e.model)], ['', false]);

// a deleted rotation that is put back still has its steps
e = open(one);
copy();
change(six('danica burst'));
const gone = {...e.model.rotations[1], rounds: [...e.model.rounds]};
manage(m => removeRotation(m, 1));
assert.equal(canTravel(e, e.past), false);
manage(m => { m.rotations.splice(1, 0, gone); chooseRotation(m, 1); });
undo();
assert.equal(now(e), 'danica skill');

// another team in the place of this one, and back
e = open(old);
change(m => { delete m.rotations; m.characters = [{key: 'mitya'}]; m.rounds = Array(6).fill('mitya skill'); });
assert.equal(e.model.rotations.length, 1);
undo();
assert.deepEqual((pack(e.model)), old);
redo();
assert.deepEqual([e.model.rotations.length, now(e)], [1, 'mitya skill']);

// what the damage is compared with: [what is in hand, the text, the gear]
const versus = () => { const x = inHand(e); return x && [x.kind, x.m.rounds[0], x.m.characters[0].cons ?? 0]; }, save = () => manage(m => { rotationNow(m).saved = [...m.rounds]; }), gear = n => change(m => { m.characters[0].cons = n; });
e = open(one);
assert.equal(versus(), null);
change(six('danica a'));
change(six('danica ab'));
assert.deepEqual(versus(), ['saved', 'danica skill', 0]);
// a change of the gear is on top of the edits, and an edit after it is compared in the new gear
gear(1);
assert.deepEqual(versus(), ['gear', 'danica ab', 0]);
change(six('danica abc'));
assert.deepEqual(versus(), ['saved', 'danica skill', 1]);
// Save ends both, and Undo past it is compared with what was saved
save();
assert.equal(versus(), null);
undo();
assert.deepEqual(versus(), ['saved', 'danica abc', 1]);
redo();
assert.equal(versus(), null);
gear(2);
assert.deepEqual(versus(), ['gear', 'danica abc', 1]);
// Discard leaves nothing in hand
change(six('danica x'));
change(m => { m.rounds = [...rotationNow(m).saved]; });
assert.equal(versus(), null);
// a copy begins anew, and the gear changed in it is in hand in the first one too
copy();
assert.equal(versus(), null);
gear(3);
go(0);
assert.deepEqual(versus(), ['gear', 'danica abc', 2]);
// a change of the inventory is one of the gear
e = open(one);
change(six('danica burst'));
e.jumps.push({at: e.past.at(-1).n, n: ++e.steps, characters: [{key: 'danica', cons: 1}, {key: 'odette'}]});
assert.deepEqual(versus(), ['gear', 'danica burst', 1]);

assert.equal(nextName({rotations: [{name: 'Long'}, {name: 'Long 2'}]}, 'Long'), 'Long 3');
assert.equal(nextName({rotations: [{name: 'Rotation 1'}]}, 'Rotation 1'), 'Rotation 2');
console.log('ok');

// equal rounds that were only set apart: Undo puts them together before it takes a step back
{
  const e = open(team('nefer skill', 'nefer'));
  change(m => { m.rounds = Array(6).fill('nefer burst'); });
  splits.add(1);
  undo();
  assert.equal(splits.size, 0);
  assert.equal(e.model.rounds[0], 'nefer burst');
  undo();
  assert.equal(e.model.rounds[0], 'nefer skill');
}
